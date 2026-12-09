//! Local reminders (no recurrence): per-task setting, global defaults, snooze and
//! the list of notifications the app should schedule.

use chrono::{Duration, NaiveDateTime};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::model::task::move_task_in;
use crate::queries::ACTIVE_SCOPE;
use crate::{Error, Id, MoveTo, Phase, Result, Store, Task};

const HOUR_KEY: &str = "reminder_hour";
const DEFAULT_KEY: &str = "default_reminder";
/// Entity id of the history events of settings (they have no row).
const SETTINGS_MARKER: &str = "00000000-0000-0000-0000-000000000000";
const DEFAULT_HOUR: u8 = 9;

/// When a task reminds. `Default` defers to the `default_reminder` setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReminderSetting {
    Default,
    Off,
    /// That many days before the due date (0 = the due day).
    DaysBefore(u8),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledReminder {
    pub task_id: Id,
    pub display_id: String,
    pub title: String,
    pub fire_at: NaiveDateTime,
}

impl Store {
    /// Hour of day (0..=23) at which reminders fire; 9 when unset.
    pub fn reminder_hour(&self) -> Result<u8> {
        Ok(self.get_setting(HOUR_KEY)?.unwrap_or(DEFAULT_HOUR))
    }

    /// Reminder applied to tasks set to `Default`; `DaysBefore(0)` when unset.
    pub fn default_reminder(&self) -> Result<ReminderSetting> {
        Ok(self
            .get_setting(DEFAULT_KEY)?
            .unwrap_or(ReminderSetting::DaysBefore(0)))
    }

    pub fn set_reminder_hour(&mut self, hour: u8) -> Result<()> {
        if hour > 23 {
            return Err(Error::Validation(format!("hour out of range: {hour}")));
        }
        self.set_recorded_setting("Cambiar hora de recordatorio", HOUR_KEY, json!(hour))
    }

    pub fn set_default_reminder(&mut self, setting: ReminderSetting) -> Result<()> {
        if setting == ReminderSetting::Default {
            return Err(Error::Validation(
                "the default reminder cannot be Default".into(),
            ));
        }
        self.set_recorded_setting(
            "Cambiar recordatorio por defecto",
            DEFAULT_KEY,
            json!(setting),
        )
    }

    /// A setting plus its `settings` history event, so undo/redo replay it.
    pub(crate) fn set_recorded_setting(
        &mut self,
        label: &str,
        key: &'static str,
        new: Value,
    ) -> Result<()> {
        self.write(label, |tx| {
            let old: Option<Value> = tx.setting(key)?;
            if old.as_ref() == Some(&new) {
                return Ok(());
            }
            tx.set_setting(key, &new)?;
            let marker: Id = SETTINGS_MARKER.parse().expect("valid uuid");
            tx.record("settings", marker, key, json!(old), new)
        })
    }

    /// Postpones a task's reminder until `until` (local time).
    pub fn snooze_reminder(&mut self, task_id: Id, until: NaiveDateTime) -> Result<Task> {
        self.write("Posponer recordatorio", |tx| {
            let before = crate::model::writable_task(tx, task_id)?;
            tx.update::<Task>(task_id, "snoozed_until", json!(until))?;
            let after = tx.get::<Task>(task_id)?;
            if after != before {
                tx.update::<Task>(
                    task_id,
                    "updated_at",
                    json!(crate::ts::format(&crate::ts::now())),
                )?;
            }
            tx.get(task_id)
        })
    }

    /// Upcoming notifications (`fire_at > now`), earliest first, at most `limit`.
    pub fn scheduled_reminders(
        &self,
        now: NaiveDateTime,
        limit: usize,
    ) -> Result<Vec<ScheduledReminder>> {
        let hour = u32::from(self.reminder_hour()?);
        let default = self.default_reminder()?;
        let tasks = self.query::<Task>(
            &format!(
                "due_date IS NOT NULL AND archived_at IS NULL AND {ACTIVE_SCOPE} \
                 AND phase_id IN (SELECT id FROM phases WHERE done = 0)"
            ),
            &[],
        )?;
        let mut out = Vec::new();
        for task in tasks {
            let days = match task.reminder {
                ReminderSetting::Off => continue,
                ReminderSetting::DaysBefore(n) => n,
                ReminderSetting::Default => match default {
                    ReminderSetting::DaysBefore(n) => n,
                    _ => continue,
                },
            };
            let Some(due) = task.due_date else { continue };
            let base = due
                .checked_sub_signed(Duration::days(i64::from(days)))
                .and_then(|day| day.and_hms_opt(hour, 0, 0));
            let Some(base) = base else {
                continue;
            };
            let fire_at = task.snoozed_until.map_or(base, |s| s.max(base));
            if fire_at > now {
                out.push(ScheduledReminder {
                    task_id: task.id,
                    display_id: self.display_id(&task)?,
                    title: task.title,
                    fire_at,
                });
            }
        }
        out.sort_by(|a, b| {
            a.fire_at
                .cmp(&b.fire_at)
                .then(a.display_id.cmp(&b.display_id))
        });
        out.truncate(limit);
        Ok(out)
    }

    /// Moves the task to its scope's first `done` phase (end of column) with the
    /// same rules as `move_task`. A task already in a done phase is returned as is.
    pub fn complete_task(&mut self, id: Id, force: bool) -> Result<Task> {
        #[cfg(test)]
        tests::before_write();
        // The check, the choice of phase and the move share one write, so another
        // process cannot complete or move the task in between.
        self.write("Completar tarea", |tx| {
            let task = tx.get::<Task>(id)?;
            let phases =
                tx.query::<Phase>("scope = ?1 ORDER BY sort, id", &[&task.scope.to_string()])?;
            if phases.iter().any(|p| p.done && p.id == task.phase_id) {
                return Ok(task);
            }
            let target = phases
                .iter()
                .find(|p| p.done)
                .ok_or_else(|| Error::Validation("scope has no done phase".into()))?;
            let to = MoveTo {
                phase_id: target.id,
                before: None,
            };
            move_task_in(tx, id, to, force)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewTask, Origin, Scope};

    thread_local! {
        static BEFORE_WRITE: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
            std::cell::RefCell::new(None);
    }

    /// Test seam: runs (once) the closure set by a test before complete_task writes.
    pub(super) fn before_write() {
        if let Some(f) = BEFORE_WRITE.with(|h| h.borrow_mut().take()) {
            f();
        }
    }

    /// Another process completing the task meanwhile: the check and the move
    /// happen in one write, so the task is returned as it is and nothing is written.
    #[test]
    fn complete_task_checks_inside_its_write() {
        let dir = tempfile::tempdir().unwrap();
        let mut user = Store::open(dir.path(), Origin::User).unwrap();
        let mut mcp = Store::open(dir.path(), Origin::Mcp).unwrap();
        let done = mcp.phases(Scope::General).unwrap()[2].id;
        let new = |title: &str, phase_id| NewTask {
            title: title.into(),
            phase_id,
            ..Default::default()
        };
        let t = mcp.create_task(new("t", None)).unwrap();
        let other = mcp.create_task(new("hecha", Some(done))).unwrap();
        let path = dir.path().to_path_buf();
        BEFORE_WRITE.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                let mut mcp = Store::open(&path, Origin::Mcp).unwrap();
                let to = MoveTo {
                    phase_id: done,
                    before: Some(other.id),
                };
                mcp.move_task(t.id, to, false).unwrap();
            }))
        });
        let completed = user.complete_task(t.id, false).unwrap();
        let by_mcp = user.task(t.id).unwrap();
        assert_eq!(completed, by_mcp);
        assert!(by_mcp.sort < other.sort, "MCP's place kept");
        assert_eq!(user.undo().unwrap(), None, "the user wrote nothing");
    }
}
