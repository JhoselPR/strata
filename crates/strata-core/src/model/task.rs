//! Tasks: the cards of a scope's board, numbered per scope (`CX-14`, `GEN-3`).

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{json, Value};

use crate::model::checklist::ChecklistItem;
use crate::model::dependency;
use crate::model::label::{ensure_scope, Label};
use crate::model::person::Person;
use crate::model::{ensure_writable, non_empty, sort_at, writable_task};
use crate::rules;
use crate::text::normalize;
use crate::{ts, Error, Id, Phase, Project, Result, Row, Scope, Store, Tx};

/// Prefix of General's display ids.
pub(crate) const GENERAL_KEY: &str = "GEN";
pub(crate) const GENERAL_COUNTER: &str = "general_next_number";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Priority {
    #[default]
    None = 0,
    Low = 1,
    Medium = 2,
    High = 3,
    Urgent = 4,
}

impl TryFrom<u8> for Priority {
    type Error = Error;

    /// `Validation` (`priority.invalid`) for numbers above 4.
    fn try_from(n: u8) -> Result<Self> {
        Ok(match n {
            0 => Priority::None,
            1 => Priority::Low,
            2 => Priority::Medium,
            3 => Priority::High,
            4 => Priority::Urgent,
            n => return Err(crate::invalid::invalid("priority.invalid", [n])),
        })
    }
}

impl Serialize for Priority {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_u8(*self as u8)
    }
}

impl<'de> Deserialize<'de> for Priority {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        Ok(match u8::deserialize(d)? {
            0 => Priority::None,
            1 => Priority::Low,
            2 => Priority::Medium,
            3 => Priority::High,
            4 => Priority::Urgent,
            n => return Err(serde::de::Error::custom(format!("invalid priority: {n}"))),
        })
    }
}

use crate::reminders::ReminderSetting;

fn default_reminder() -> ReminderSetting {
    ReminderSetting::Default
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: Id,
    pub scope: Scope,
    pub number: u32,
    pub title: String,
    pub description_md: String,
    pub phase_id: Id,
    pub sort: f64,
    pub priority: Priority,
    pub label_ids: Vec<Id>,
    pub assignee_id: Option<Id>,
    pub start_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub pinned: bool,
    #[serde(with = "crate::ts::option")]
    pub archived_at: Option<DateTime<Utc>>,
    #[serde(default = "default_reminder")]
    pub reminder: ReminderSetting,
    pub snoozed_until: Option<NaiveDateTime>,
    #[serde(with = "crate::ts")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "crate::ts")]
    pub updated_at: DateTime<Utc>,
}

impl Row for Task {
    const TABLE: &'static str = "tasks";
    const JSON_COLUMNS: &'static [&'static str] = &["label_ids", "reminder"];
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewTask {
    pub scope: Scope,
    pub title: String,
    /// `None`: the scope's first phase.
    pub phase_id: Option<Id>,
    pub priority: Priority,
    pub label_ids: Vec<Id>,
    pub assignee_id: Option<Id>,
    pub start_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub description_md: String,
}

impl Default for NewTask {
    fn default() -> Self {
        NewTask {
            scope: Scope::General,
            title: String::new(),
            phase_id: None,
            priority: Priority::None,
            label_ids: Vec::new(),
            assignee_id: None,
            start_date: None,
            due_date: None,
            description_md: String::new(),
        }
    }
}

/// `Some` fields change; for nullable fields `Some(None)` clears the value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TaskPatch {
    pub title: Option<String>,
    pub description_md: Option<String>,
    pub priority: Option<Priority>,
    pub label_ids: Option<Vec<Id>>,
    pub assignee_id: Option<Option<Id>>,
    pub start_date: Option<Option<NaiveDate>>,
    pub due_date: Option<Option<NaiveDate>>,
    pub pinned: Option<bool>,
    pub reminder: Option<ReminderSetting>,
}

/// Destination of `move_task`: a phase, placed before `before` (or last if `None`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveTo {
    pub phase_id: Id,
    pub before: Option<Id>,
}

/// Earliest and latest start/due date accepted anywhere (create, update, quick
/// syntax, import), so date arithmetic downstream can never overflow.
pub(crate) const MIN_DATE: NaiveDate = match NaiveDate::from_ymd_opt(1900, 1, 1) {
    Some(d) => d,
    None => panic!("valid date"),
};
pub(crate) const MAX_DATE: NaiveDate = match NaiveDate::from_ymd_opt(2200, 12, 31) {
    Some(d) => d,
    None => panic!("valid date"),
};

/// Whether `date` is within `MIN_DATE..=MAX_DATE`.
pub(crate) fn date_in_range(date: NaiveDate) -> bool {
    (MIN_DATE..=MAX_DATE).contains(&date)
}

/// `Validation` unless `date` (if any) is within `MIN_DATE..=MAX_DATE`.
pub(crate) fn validate_date_range(field: &str, date: Option<NaiveDate>) -> Result<()> {
    match date {
        Some(d) if !date_in_range(d) => Err(crate::invalid::invalid(
            "task.date_range",
            [field.to_string(), d.to_string(), MIN_DATE.to_string(), MAX_DATE.to_string()],
        )),
        _ => Ok(()),
    }
}

pub(crate) fn validate_dates(start: Option<NaiveDate>, due: Option<NaiveDate>) -> Result<()> {
    validate_date_range("start_date", start)?;
    validate_date_range("due_date", due)?;
    validate_order(start, due)
}

fn validate_order(start: Option<NaiveDate>, due: Option<NaiveDate>) -> Result<()> {
    match (start, due) {
        (Some(s), Some(d)) if s > d => Err(crate::invalid::invalid("task.start_after_due", [s, d])),
        _ => Ok(()),
    }
}

fn validate_labels(tx: &Tx<'_>, scope: Scope, label_ids: &[Id]) -> Result<()> {
    for id in label_ids {
        if tx.get::<Label>(*id)?.scope != scope {
            return Err(crate::invalid::invalid("task.label_scope", [id]));
        }
    }
    Ok(())
}

fn ensure_phase_in_scope(tx: &Tx<'_>, phase_id: Id, scope: Scope) -> Result<()> {
    if tx.get::<Phase>(phase_id)?.scope != scope {
        return Err(crate::invalid::invalid("task.phase_scope", [phase_id]));
    }
    Ok(())
}

/// The task number after `n`; `Validation` once a scope's numbers run out
/// (numbers are never reused, so there is no wrapping around).
pub(crate) fn next_number(n: u32) -> Result<u32> {
    n.checked_add(1)
        .ok_or_else(|| crate::invalid::invalid0("task.numbers_exhausted"))
}

/// Takes the scope's next task number and advances the counter, inside the
/// caller's write so two creates never share a number.
fn take_number(tx: &mut Tx<'_>, scope: Scope) -> Result<u32> {
    match scope {
        Scope::General => {
            let n = tx.setting::<u32>(GENERAL_COUNTER)?.unwrap_or(1);
            tx.set_setting(GENERAL_COUNTER, &next_number(n)?)?;
            Ok(n)
        }
        Scope::Project(id) => {
            let n = tx.get::<Project>(id)?.next_number;
            tx.update::<Project>(id, "next_number", json!(next_number(n)?))?;
            Ok(n)
        }
    }
}

/// Sort keys of the tasks in `phase_id` other than `except`, ascending, with their ids.
fn column(tx: &Tx<'_>, phase_id: Id, except: Option<Id>) -> Result<Vec<(Id, f64)>> {
    Ok(tx
        .query::<Task>("phase_id = ?1 ORDER BY sort, id", &[&phase_id])?
        .into_iter()
        .filter(|t| Some(t.id) != except)
        .map(|t| (t.id, t.sort))
        .collect())
}

/// Sort key for a task placed before `before` in the column, or last.
fn place(column: &[(Id, f64)], before: Option<Id>) -> Result<f64> {
    let sorts: Vec<f64> = column.iter().map(|(_, s)| *s).collect();
    let index = match before {
        None => sorts.len(),
        Some(b) => column
            .iter()
            .position(|(id, _)| *id == b)
            .ok_or_else(|| crate::invalid::invalid("task.not_in_phase", [b]))?,
    };
    Ok(sort_at(&sorts, index))
}

fn touch(tx: &mut Tx<'_>, before: &Task) -> Result<Task> {
    let after = tx.get::<Task>(before.id)?;
    if after != *before {
        tx.update::<Task>(before.id, "updated_at", json!(ts::format(&ts::now())))?;
    }
    tx.get(before.id)
}

fn externalize(tx: &mut Tx<'_>, dep_id: Id, text: String) -> Result<()> {
    tx.update::<dependency::Dependency>(dep_id, "kind", json!("external"))?;
    tx.update::<dependency::Dependency>(dep_id, "target_task_id", json!(null))?;
    tx.update::<dependency::Dependency>(dep_id, "text", json!(text))?;
    Ok(())
}

/// `"CX-14"` / `"GEN-3"`, read inside a write.
fn display_in_tx(tx: &Tx<'_>, task: &Task) -> Result<String> {
    let key = match task.scope {
        Scope::General => GENERAL_KEY.to_owned(),
        Scope::Project(p) => tx.get::<Project>(p)?.key,
    };
    Ok(format!("{key}-{}", task.number))
}

/// `create_task` inside a write; `title` is already trimmed and non-empty and the
/// dates already validated.
pub(crate) fn create_task_in(tx: &mut Tx<'_>, new: NewTask, title: String) -> Result<Task> {
    ensure_scope(tx, new.scope)?;
    ensure_writable(tx, new.scope)?;
    let phase_id = match new.phase_id {
        Some(id) => {
            ensure_phase_in_scope(tx, id, new.scope)?;
            id
        }
        None => tx
            .query::<Phase>("scope = ?1 ORDER BY sort, id", &[&new.scope.to_string()])?
            .first()
            .map(|p| p.id)
            .ok_or_else(|| crate::invalid::invalid0("scope.no_phases"))?,
    };
    validate_labels(tx, new.scope, &new.label_ids)?;
    if let Some(id) = new.assignee_id {
        tx.get::<Person>(id)?;
    }
    let sort = place(&column(tx, phase_id, None)?, None)?;
    let number = take_number(tx, new.scope)?;
    let now = ts::now();
    let task = Task {
        id: Id::new(),
        scope: new.scope,
        number,
        title,
        description_md: new.description_md,
        phase_id,
        sort,
        priority: new.priority,
        label_ids: new.label_ids,
        assignee_id: new.assignee_id,
        start_date: new.start_date,
        due_date: new.due_date,
        pinned: false,
        archived_at: None,
        reminder: default_reminder(),
        snoozed_until: None,
        created_at: now,
        updated_at: now,
    };
    tx.insert(&task)?;
    Ok(task)
}

impl Store {
    /// Archives a task. Non-archived tasks that depend on it block this unless
    /// `force`; with `force` their dependencies stay as they are.
    pub fn archive_task(&mut self, id: Id, force: bool) -> Result<Task> {
        self.write("task.archive", |tx| {
            let task = writable_task(tx, id)?;
            if task.archived_at.is_some() {
                return Ok(task);
            }
            if !force {
                let mut dependents: Vec<Id> = Vec::new();
                for d in tx.query::<dependency::Dependency>(
                    "kind = 'task' AND target_task_id = ?1 ORDER BY sort, id",
                    &[&id],
                )? {
                    if tx.get::<Task>(d.task_id)?.archived_at.is_none()
                        && !dependents.contains(&d.task_id)
                    {
                        dependents.push(d.task_id);
                    }
                }
                if !dependents.is_empty() {
                    return Err(Error::HasDependents(dependents));
                }
            }
            tx.update::<Task>(id, "archived_at", json!(ts::format(&ts::now())))?;
            touch(tx, &task)
        })
    }

    pub fn restore_task(&mut self, id: Id) -> Result<Task> {
        self.write("task.restore", |tx| {
            let task = writable_task(tx, id)?;
            tx.update::<Task>(id, "archived_at", json!(null))?;
            touch(tx, &task)
        })
    }

    /// Permanently deletes an archived task with its checklist and its own
    /// dependencies. Other tasks' dependencies on it become External
    /// (`"{display id} {title}"`). Its number is never reused.
    pub fn delete_task_permanently(&mut self, id: Id) -> Result<()> {
        self.write("task.delete", |tx| {
            let task = writable_task(tx, id)?;
            if task.archived_at.is_none() {
                return Err(Error::NotArchived);
            }
            let text = format!("{} {}", display_in_tx(tx, &task)?, task.title);
            let incoming = tx
                .query::<dependency::Dependency>("kind = 'task' AND target_task_id = ?1", &[&id])?;
            for d in incoming {
                externalize(tx, d.id, text.clone())?;
            }
            for d in tx.query::<dependency::Dependency>("task_id = ?1", &[&id])? {
                tx.delete::<dependency::Dependency>(d.id)?;
            }
            for item in tx.query::<ChecklistItem>("task_id = ?1", &[&id])? {
                tx.delete::<ChecklistItem>(item.id)?;
            }
            tx.delete::<Task>(id)
        })
    }

    /// Creates a task in `phase_id` (default: the scope's first phase), at the end of its column.
    pub fn create_task(&mut self, new: NewTask) -> Result<Task> {
        let title = non_empty("title", &new.title)?;
        validate_dates(new.start_date, new.due_date)?;
        self.write("task.create", |tx| create_task_in(tx, new, title))
    }

    pub fn update_task(&mut self, id: Id, patch: TaskPatch) -> Result<Task> {
        let title = patch
            .title
            .as_deref()
            .map(|t| non_empty("title", t))
            .transpose()?;
        validate_date_range("start_date", patch.start_date.flatten())?;
        validate_date_range("due_date", patch.due_date.flatten())?;
        self.write("task.edit", |tx| {
            let before = writable_task(tx, id)?;
            validate_order(
                patch.start_date.unwrap_or(before.start_date),
                patch.due_date.unwrap_or(before.due_date),
            )?;
            if let Some(ids) = &patch.label_ids {
                validate_labels(tx, before.scope, ids)?;
            }
            if let Some(Some(person)) = patch.assignee_id {
                tx.get::<Person>(person)?;
            }
            let fields = [
                ("title", title.map(Value::from)),
                ("description_md", patch.description_md.map(Value::from)),
                ("priority", patch.priority.map(|p| json!(p))),
                ("label_ids", patch.label_ids.map(|v| json!(v))),
                ("assignee_id", patch.assignee_id.map(|v| json!(v))),
                ("start_date", patch.start_date.map(|v| json!(v))),
                ("due_date", patch.due_date.map(|v| json!(v))),
                ("pinned", patch.pinned.map(Value::from)),
                ("reminder", patch.reminder.map(|r| json!(r))),
            ];
            for (field, value) in fields {
                if let Some(value) = value {
                    tx.update::<Task>(id, field, value)?;
                }
            }
            // A new due date invalidates any snooze.
            if before.snoozed_until.is_some()
                && patch.due_date.is_some_and(|d| d != before.due_date)
            {
                tx.update::<Task>(id, "snoozed_until", json!(null))?;
            }
            touch(tx, &before)
        })
    }

    pub fn task(&self, id: Id) -> Result<Task> {
        self.query::<Task>("id = ?1", &[&id])?
            .pop()
            .ok_or_else(|| Error::NotFound {
                kind: Task::TABLE,
                id: id.to_string(),
            })
    }

    /// `"CX-14"` for project tasks, `"GEN-3"` for General.
    pub fn display_id(&self, task: &Task) -> Result<String> {
        let key = match task.scope {
            Scope::General => GENERAL_KEY.to_owned(),
            Scope::Project(id) => self.project(id)?.key,
        };
        Ok(format!("{key}-{}", task.number))
    }

    /// Finds a task by its display id, ignoring case (`"cx-2"`).
    pub fn task_by_display_id(&self, display_id: &str) -> Result<Task> {
        let not_found = || Error::NotFound {
            kind: Task::TABLE,
            id: display_id.to_owned(),
        };
        let (key, number) = display_id.trim().rsplit_once('-').ok_or_else(not_found)?;
        let number: u32 = number.parse().map_err(|_| not_found())?;
        let scope = if normalize(key) == normalize(GENERAL_KEY) {
            Scope::General
        } else {
            let project = self
                .query::<Project>("key = ?1 COLLATE NOCASE", &[&key.trim()])?
                .pop()
                .ok_or_else(not_found)?;
            Scope::Project(project.id)
        };
        self.query::<Task>("scope = ?1 AND number = ?2", &[&scope.to_string(), &number])?
            .pop()
            .ok_or_else(not_found)
    }

    /// Relocates a task to another scope in one write. It takes a fresh number in the
    /// target (old numbers are never reused), goes to the end of `phase_id` (default:
    /// the target's first phase) without evaluating phase rules, keeps only the labels
    /// whose normalized name exists in the target, and turns its Task dependencies, in
    /// both directions, into External ones reading `"{old display id} {title}"`.
    pub fn move_task_to_scope(
        &mut self,
        id: Id,
        target: Scope,
        phase_id: Option<Id>,
    ) -> Result<Task> {
        self.write("task.move_scope", |tx| {
            let before = writable_task(tx, id)?;
            ensure_writable(tx, target)?;
            if before.scope == target {
                return Err(crate::invalid::invalid0("task.same_scope"));
            }
            ensure_scope(tx, target)?;
            let phase_id = match phase_id {
                Some(p) => {
                    ensure_phase_in_scope(tx, p, target)?;
                    p
                }
                None => tx
                    .query::<Phase>("scope = ?1 ORDER BY sort, id", &[&target.to_string()])?
                    .first()
                    .map(|p| p.id)
                    .ok_or_else(|| crate::invalid::invalid0("scope.no_phases"))?,
            };
            let key_of = |tx: &Tx<'_>, scope: Scope| -> Result<String> {
                Ok(match scope {
                    Scope::General => GENERAL_KEY.to_owned(),
                    Scope::Project(p) => tx.get::<Project>(p)?.key,
                })
            };
            // Labels by normalized name.
            let old_labels = tx.query::<Label>("scope = ?1", &[&before.scope.to_string()])?;
            let new_labels = tx.query::<Label>("scope = ?1", &[&target.to_string()])?;
            let mut label_ids: Vec<Id> = Vec::new();
            for lid in &before.label_ids {
                let Some(old) = old_labels.iter().find(|l| l.id == *lid) else {
                    continue;
                };
                let wanted = normalize(&old.name);
                if let Some(m) = new_labels.iter().find(|l| normalize(&l.name) == wanted) {
                    if !label_ids.contains(&m.id) {
                        label_ids.push(m.id);
                    }
                }
            }
            // Dependencies on this task, then of this task.
            let old_display = format!("{}-{}", key_of(tx, before.scope)?, before.number);
            let incoming = tx
                .query::<dependency::Dependency>("kind = 'task' AND target_task_id = ?1", &[&id])?;
            let outgoing =
                tx.query::<dependency::Dependency>("kind = 'task' AND task_id = ?1", &[&id])?;
            for d in incoming {
                let text = format!("{old_display} {}", before.title);
                externalize(tx, d.id, text)?;
            }
            for d in outgoing {
                let Some(target_id) = d.target_task_id else {
                    continue;
                };
                let other = tx.get::<Task>(target_id)?;
                let text = format!(
                    "{}-{} {}",
                    key_of(tx, other.scope)?,
                    other.number,
                    other.title
                );
                externalize(tx, d.id, text)?;
            }
            let sort = place(&column(tx, phase_id, Some(id))?, None)?;
            let number = take_number(tx, target)?;
            // (scope, number) is unique and updates are per field. Always park the
            // number at 0, a reserved slot (task numbers start at 1):
            // (old, n) -> (old, 0) -> (target, 0) -> (target, m). Replayed backwards
            // or forwards, no step can meet a number handed out since by anyone.
            tx.update::<Task>(id, "number", json!(0))?;
            tx.update::<Task>(id, "scope", json!(target))?;
            tx.update::<Task>(id, "number", json!(number))?;
            tx.update::<Task>(id, "phase_id", json!(phase_id))?;
            tx.update::<Task>(id, "sort", json!(sort))?;
            tx.update::<Task>(id, "label_ids", json!(label_ids))?;
            touch(tx, &before)
        })
    }

    /// Moves a task to `to.phase_id`, before `to.before` or at the end. Within the
    /// same phase this reorders and no rules apply. Otherwise the destination's rules
    /// are checked: violations fail with `RuleViolation` unless `force`, which moves
    /// anyway and records a `rule_override` event.
    pub fn move_task(&mut self, id: Id, to: MoveTo, force: bool) -> Result<Task> {
        self.write("task.move", |tx| move_task_in(tx, id, to, force))
    }
}

/// `move_task` inside the caller's write.
pub(crate) fn move_task_in(tx: &mut Tx<'_>, id: Id, to: MoveTo, force: bool) -> Result<Task> {
    let before = writable_task(tx, id)?;
    ensure_phase_in_scope(tx, to.phase_id, before.scope)?;
    if to.before == Some(id) {
        return Err(crate::invalid::invalid0("task.before_itself"));
    }
    let violations = if to.phase_id == before.phase_id {
        Vec::new()
    } else {
        let target = tx.get::<Phase>(to.phase_id)?;
        let phases: Vec<(Id, String)> = tx
            .query::<Phase>("scope = ?1 ORDER BY sort, id", &[&before.scope.to_string()])?
            .into_iter()
            .map(|p| (p.id, p.name))
            .collect();
        let others = tx
            .query::<Task>(
                "phase_id = ?1 AND archived_at IS NULL AND id != ?2",
                &[&to.phase_id, &id],
            )?
            .len();
        let pending = if target.rules.block_pending_deps {
            dependency::pending_in_tx(tx, id)?
        } else {
            0
        };
        rules::evaluate(
            &target.rules,
            &before,
            before.phase_id,
            &phases,
            others,
            pending,
        )
    };
    if !violations.is_empty() && !force {
        return Err(Error::RuleViolation(violations));
    }
    let sort = place(&column(tx, to.phase_id, Some(id))?, to.before)?;
    if !violations.is_empty() {
        tx.record("tasks", id, "rule_override", json!(null), json!(violations))?;
    }
    tx.update::<Task>(id, "phase_id", json!(to.phase_id))?;
    tx.update::<Task>(id, "sort", json!(sort))?;
    touch(tx, &before)
}
