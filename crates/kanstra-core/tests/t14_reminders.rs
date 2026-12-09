use chrono::{NaiveDate, NaiveDateTime};
use kanstra_core::{
    Error, Id, MoveTo, NewCollection, NewProject, NewTask, Origin, PhaseRules, ReminderSetting,
    RequiredField, Scope, Store, Task, TaskPatch,
};

fn open(dir: &tempfile::TempDir) -> Store {
    Store::open(dir.path(), Origin::User).unwrap()
}

fn project(store: &mut Store) -> (Scope, Id) {
    let c = store
        .create_collection(NewCollection {
            name: "Col".into(),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap();
    let p = store
        .create_project(NewProject {
            collection_id: c.id,
            name: "Proyecto".into(),
            key: "CX".into(),
            symbol: "rocket".into(),
        })
        .unwrap();
    (Scope::Project(p.id), p.id)
}

fn d(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2030, 1, day).unwrap()
}

fn at(day: u32, h: u32) -> NaiveDateTime {
    d(day).and_hms_opt(h, 0, 0).unwrap()
}

fn task(store: &mut Store, scope: Scope, title: &str, due: Option<NaiveDate>) -> Task {
    store
        .create_task(NewTask {
            scope,
            title: title.into(),
            due_date: due,
            ..Default::default()
        })
        .unwrap()
}

fn patch_reminder(store: &mut Store, id: Id, r: ReminderSetting) {
    store
        .update_task(
            id,
            TaskPatch {
                reminder: Some(r),
                ..Default::default()
            },
        )
        .unwrap();
}

#[test]
fn default_reminder_fires_on_due_day_at_9() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    assert_eq!(s.reminder_hour().unwrap(), 9);
    assert_eq!(
        s.default_reminder().unwrap(),
        ReminderSetting::DaysBefore(0)
    );
    let t = task(&mut s, Scope::General, "a", Some(d(10)));
    task(&mut s, Scope::General, "sin fecha", None);
    let r = s.scheduled_reminders(at(1, 0), 64).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].task_id, t.id);
    assert_eq!(r[0].display_id, "GEN-1");
    assert_eq!(r[0].title, "a");
    assert_eq!(r[0].fire_at, at(10, 9));
    // Past fire times are dropped.
    assert!(s.scheduled_reminders(at(10, 9), 64).unwrap().is_empty());

    s.set_reminder_hour(7).unwrap();
    assert_eq!(
        s.scheduled_reminders(at(1, 0), 64).unwrap()[0].fire_at,
        at(10, 7)
    );
    assert!(matches!(s.set_reminder_hour(24), Err(Error::Validation(_))));
    assert!(matches!(
        s.set_default_reminder(ReminderSetting::Default),
        Err(Error::Validation(_))
    ));
    s.set_default_reminder(ReminderSetting::DaysBefore(2))
        .unwrap();
    assert_eq!(
        s.scheduled_reminders(at(1, 0), 64).unwrap()[0].fire_at,
        at(8, 7)
    );
    s.set_default_reminder(ReminderSetting::Off).unwrap();
    assert!(s.scheduled_reminders(at(1, 0), 64).unwrap().is_empty());
}

#[test]
fn days_before_and_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let a = task(&mut s, Scope::General, "a", Some(d(10)));
    let b = task(&mut s, Scope::General, "b", Some(d(10)));
    patch_reminder(&mut s, a.id, ReminderSetting::DaysBefore(3));
    patch_reminder(&mut s, b.id, ReminderSetting::Off);
    assert_eq!(
        s.task(a.id).unwrap().reminder,
        ReminderSetting::DaysBefore(3)
    );
    let r = s.scheduled_reminders(at(1, 0), 64).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].task_id, a.id);
    assert_eq!(r[0].fire_at, at(7, 9));
}

#[test]
fn done_phase_and_archived_excluded() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let (scope, pid) = project(&mut s);
    let done_phase = s
        .phases(scope)
        .unwrap()
        .into_iter()
        .find(|p| p.done)
        .unwrap();
    let a = task(&mut s, scope, "hecha", Some(d(10)));
    let b = task(&mut s, scope, "archivada", Some(d(10)));
    let c = task(&mut s, scope, "viva", Some(d(10)));
    s.move_task(
        a.id,
        MoveTo {
            phase_id: done_phase.id,
            before: None,
        },
        false,
    )
    .unwrap();
    s.archive_task(b.id, false).unwrap();
    let ids: Vec<Id> = s
        .scheduled_reminders(at(1, 0), 64)
        .unwrap()
        .iter()
        .map(|r| r.task_id)
        .collect();
    assert_eq!(ids, vec![c.id]);
    s.archive_project(pid).unwrap();
    assert!(s.scheduled_reminders(at(1, 0), 64).unwrap().is_empty());
}

#[test]
fn snooze_moves_fire_time_and_due_change_clears_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let t = task(&mut s, Scope::General, "a", Some(d(10)));
    s.snooze_reminder(t.id, at(5, 15)).unwrap();
    assert_eq!(s.task(t.id).unwrap().snoozed_until, Some(at(5, 15)));
    assert_eq!(
        s.scheduled_reminders(at(1, 0), 64).unwrap()[0].fire_at,
        at(10, 9)
    );
    // A snooze later than the computed time wins.
    s.snooze_reminder(t.id, at(12, 15)).unwrap();
    assert_eq!(
        s.scheduled_reminders(at(1, 0), 64).unwrap()[0].fire_at,
        at(12, 15)
    );
    // Same due date keeps it; a new one clears it.
    s.update_task(
        t.id,
        TaskPatch {
            due_date: Some(Some(d(10))),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.task(t.id).unwrap().snoozed_until, Some(at(12, 15)));
    s.update_task(
        t.id,
        TaskPatch {
            due_date: Some(Some(d(20))),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.task(t.id).unwrap().snoozed_until, None);
    assert_eq!(
        s.scheduled_reminders(at(1, 0), 64).unwrap()[0].fire_at,
        at(20, 9)
    );
    // Undo restores both due date and snooze (one evented write).
    s.undo().unwrap();
    assert_eq!(s.task(t.id).unwrap().snoozed_until, Some(at(12, 15)));
}

#[test]
fn respects_limit_and_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    for (title, day) in [("c", 15), ("a", 3), ("b", 9), ("d", 20)] {
        task(&mut s, Scope::General, title, Some(d(day)));
    }
    let titles: Vec<String> = s
        .scheduled_reminders(at(1, 0), 3)
        .unwrap()
        .into_iter()
        .map(|r| r.title)
        .collect();
    assert_eq!(titles, ["a", "b", "c"]);
}

#[test]
fn complete_task_moves_to_first_done_phase_with_rules() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let (scope, _) = project(&mut s);
    let done = s
        .phases(scope)
        .unwrap()
        .into_iter()
        .find(|p| p.done)
        .unwrap();
    s.set_phase_rules(
        done.id,
        PhaseRules {
            required: vec![RequiredField::DueDate],
            ..Default::default()
        },
    )
    .unwrap();
    let t = task(&mut s, scope, "a", None);
    assert!(matches!(
        s.complete_task(t.id, false),
        Err(Error::RuleViolation(_))
    ));
    let moved = s.complete_task(t.id, true).unwrap();
    assert_eq!(moved.phase_id, done.id);
    // Already done: unchanged, no new event.
    let events = s.history(t.id).unwrap().len();
    let again = s.complete_task(t.id, false).unwrap();
    assert_eq!(again, moved);
    assert_eq!(s.history(t.id).unwrap().len(), events);

    // A scope without done phases is a validation error.
    let u = task(&mut s, scope, "b", None);
    s.update_phase(
        done.id,
        kanstra_core::PhasePatch {
            done: Some(false),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(matches!(
        s.complete_task(u.id, true),
        Err(Error::Validation(_))
    ));
}

#[test]
fn undo_of_reminder_hour_restores_previous() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    s.set_reminder_hour(7).unwrap();
    s.set_reminder_hour(18).unwrap();
    assert_eq!(s.reminder_hour().unwrap(), 18);
    s.undo().unwrap();
    assert_eq!(s.reminder_hour().unwrap(), 7);
    s.redo().unwrap();
    assert_eq!(s.reminder_hour().unwrap(), 18);
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(s.reminder_hour().unwrap(), 9);
    s.set_default_reminder(ReminderSetting::Off).unwrap();
    s.undo().unwrap();
    assert_eq!(
        s.default_reminder().unwrap(),
        ReminderSetting::DaysBefore(0)
    );
}

/// A due date stored by an older build or another tool, out of the valid range,
/// never makes `scheduled_reminders` panic: it is skipped.
#[test]
fn reminder_arithmetic_never_panics() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let t = task(&mut store, Scope::General, "antigua", Some(d(10)));
    patch_reminder(&mut store, t.id, ReminderSetting::DaysBefore(3));
    let ok = task(&mut store, Scope::General, "normal", Some(d(10)));
    rusqlite::Connection::open(dir.path().join("kanstra.db"))
        .unwrap()
        .execute(
            "UPDATE tasks SET due_date = ?1 WHERE id = ?2",
            rusqlite::params![NaiveDate::MIN.to_string(), t.id.to_string()],
        )
        .unwrap();
    let got = store.scheduled_reminders(at(1, 0), 10).unwrap();
    assert_eq!(
        got.iter().map(|r| r.task_id).collect::<Vec<_>>(),
        vec![ok.id]
    );
}
