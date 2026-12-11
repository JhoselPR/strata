use chrono::NaiveDate;
use strata_core::{
    Error, Id, MoveTo, NewCollection, NewProject, NewTask, Origin, Priority, Scope, Store,
    TaskPatch,
};

fn open(dir: &tempfile::TempDir) -> Store {
    Store::open(dir.path(), Origin::User).unwrap()
}

fn project(store: &mut Store, key: &str) -> Scope {
    let c = store
        .create_collection(NewCollection {
            name: format!("Col {key}"),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap();
    let p = store
        .create_project(NewProject {
            collection_id: c.id,
            name: format!("Proyecto {key}"),
            key: key.into(),
            symbol: "rocket".into(),
        })
        .unwrap();
    Scope::Project(p.id)
}

fn task(store: &mut Store, scope: Scope, title: &str) -> strata_core::Task {
    store
        .create_task(NewTask {
            scope,
            title: title.into(),
            ..Default::default()
        })
        .unwrap()
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn task_numbers_increment_per_scope() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let cx = project(&mut store, "CX");
    let a = task(&mut store, cx, "a");
    let b = task(&mut store, cx, "b");
    let g = task(&mut store, Scope::General, "g");
    assert_eq!((a.number, b.number, g.number), (1, 2, 1));
    assert_eq!(store.display_id(&a).unwrap(), "CX-1");
    assert_eq!(store.display_id(&b).unwrap(), "CX-2");
    assert_eq!(store.display_id(&g).unwrap(), "GEN-1");
    let Scope::Project(pid) = cx else { panic!() };
    assert_eq!(store.project(pid).unwrap().next_number, 3);
    assert_eq!(
        store.get_setting::<u32>("general_next_number").unwrap(),
        Some(2)
    );
}

#[test]
fn new_task_defaults_to_first_phase_end_of_column() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let cx = project(&mut store, "CX");
    let first = store.phases(cx).unwrap()[0].id;
    let a = task(&mut store, cx, "a");
    let b = task(&mut store, cx, "b");
    assert_eq!(a.phase_id, first);
    assert_eq!(b.phase_id, first);
    assert!(b.sort > a.sort);
    assert_eq!(a.priority, Priority::None);
    assert!(!a.pinned && a.archived_at.is_none() && a.label_ids.is_empty());
    assert_eq!(a.reminder, strata_core::ReminderSetting::Default);
    assert_eq!(store.task(a.id).unwrap(), a);
}

#[test]
fn move_task_before_other_reorders() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let cx = project(&mut store, "CX");
    let a = task(&mut store, cx, "a");
    let b = task(&mut store, cx, "b");
    let c = task(&mut store, cx, "c");
    let moved = store
        .move_task(
            c.id,
            MoveTo {
                phase_id: a.phase_id,
                before: Some(a.id),
            },
            false,
        )
        .unwrap();
    let mut all = [a.id, b.id, c.id].map(|id| store.task(id).unwrap());
    all.sort_by(|x, y| x.sort.total_cmp(&y.sort));
    let order: Vec<Id> = all.iter().map(|t| t.id).collect();
    assert_eq!(order, [c.id, a.id, b.id]);
    assert_eq!(moved.id, c.id);
    // before: None moves to the end.
    let moved = store
        .move_task(
            c.id,
            MoveTo {
                phase_id: a.phase_id,
                before: None,
            },
            false,
        )
        .unwrap();
    assert!(moved.sort > store.task(b.id).unwrap().sort);
}

#[test]
fn move_task_to_other_phase_appends() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let cx = project(&mut store, "CX");
    let phases = store.phases(cx).unwrap();
    let a = task(&mut store, cx, "a");
    let b = task(&mut store, cx, "b");
    let m1 = store
        .move_task(
            a.id,
            MoveTo {
                phase_id: phases[1].id,
                before: None,
            },
            false,
        )
        .unwrap();
    let m2 = store
        .move_task(
            b.id,
            MoveTo {
                phase_id: phases[1].id,
                before: None,
            },
            false,
        )
        .unwrap();
    assert_eq!(m1.phase_id, phases[1].id);
    assert!(m2.sort > m1.sort);
    // A phase of another scope is rejected.
    let other = project(&mut store, "OT");
    let foreign = store.phases(other).unwrap()[0].id;
    let err = store.move_task(
        a.id,
        MoveTo {
            phase_id: foreign,
            before: None,
        },
        false,
    );
    assert!(matches!(err, Err(Error::Validation(_))));
}

#[test]
fn rejects_start_after_due() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let err = store.create_task(NewTask {
        scope: Scope::General,
        title: "x".into(),
        start_date: Some(d(2026, 12, 10)),
        due_date: Some(d(2026, 12, 9)),
        ..Default::default()
    });
    assert!(matches!(err, Err(Error::Validation(_))));
    let t = task(&mut store, Scope::General, "x");
    let t = store
        .update_task(
            t.id,
            TaskPatch {
                due_date: Some(Some(d(2026, 12, 9))),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(t.due_date, Some(d(2026, 12, 9)));
    let err = store.update_task(
        t.id,
        TaskPatch {
            start_date: Some(Some(d(2026, 12, 10))),
            ..Default::default()
        },
    );
    assert!(matches!(err, Err(Error::Validation(_))));
    let err = store.update_task(
        t.id,
        TaskPatch {
            title: Some("  ".into()),
            ..Default::default()
        },
    );
    assert!(matches!(err, Err(Error::Validation(_))));
}

#[test]
fn rejects_label_from_other_scope() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let cx = project(&mut store, "CX");
    let bug = store.create_label(cx, "Bug", "#EF4444").unwrap();
    let gen_label = store
        .create_label(Scope::General, "Casa", "#22C55E")
        .unwrap();
    let err = store.create_task(NewTask {
        scope: cx,
        title: "x".into(),
        label_ids: vec![gen_label.id],
        ..Default::default()
    });
    assert!(matches!(err, Err(Error::Validation(_))));
    let t = store
        .create_task(NewTask {
            scope: cx,
            title: "x".into(),
            label_ids: vec![bug.id],
            ..Default::default()
        })
        .unwrap();
    assert_eq!(t.label_ids, [bug.id]);
    let err = store.update_task(
        t.id,
        TaskPatch {
            label_ids: Some(vec![gen_label.id]),
            ..Default::default()
        },
    );
    assert!(matches!(err, Err(Error::Validation(_))));
    // A failed create used no task number.
    assert_eq!(t.number, 1);
}

#[test]
fn task_by_display_id_is_case_insensitive() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let cx = project(&mut store, "CX");
    task(&mut store, cx, "a");
    let b = task(&mut store, cx, "b");
    let g = task(&mut store, Scope::General, "g");
    assert_eq!(store.task_by_display_id("cx-2").unwrap().id, b.id);
    assert_eq!(store.task_by_display_id("CX-2").unwrap().id, b.id);
    assert_eq!(store.task_by_display_id("gen-1").unwrap().id, g.id);
    assert!(matches!(
        store.task_by_display_id("cx-9"),
        Err(Error::NotFound { .. })
    ));
    assert!(matches!(
        store.task_by_display_id("nope"),
        Err(Error::NotFound { .. })
    ));
}

#[test]
fn task_fields_roundtrip_and_people_labels() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let ana = store.create_person("Ana", "#3B82F6").unwrap();
    assert!(matches!(
        store.create_person("ANA", "#3B82F6"),
        Err(Error::Validation(_))
    ));
    let l = store
        .create_label(Scope::General, "Café", "#EF4444")
        .unwrap();
    assert!(matches!(
        store.create_label(Scope::General, "cafe", "#EF4444"),
        Err(Error::Validation(_))
    ));
    let l = store
        .update_label(l.id, None, Some("#000000".into()))
        .unwrap();
    assert_eq!(store.list_labels(Scope::General).unwrap(), [l]);
    assert_eq!(
        store
            .update_person(ana.id, Some("Ana B".into()), None)
            .unwrap()
            .name,
        "Ana B"
    );
    assert_eq!(store.list_people().unwrap().len(), 1);
    let t = task(&mut store, Scope::General, "x");
    let snooze = d(2026, 12, 9).and_hms_opt(10, 30, 0).unwrap();
    let t = store
        .update_task(
            t.id,
            TaskPatch {
                priority: Some(Priority::Urgent),
                assignee_id: Some(Some(ana.id)),
                pinned: Some(true),
                description_md: Some("hola".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(
        (t.priority, t.assignee_id, t.pinned),
        (Priority::Urgent, Some(ana.id), true)
    );
    // snoozed_until round-trips through Tx::update validation.
    store
        .write("x", |tx| {
            tx.update::<strata_core::Task>(t.id, "snoozed_until", serde_json::json!(snooze))
        })
        .unwrap();
    assert_eq!(store.task(t.id).unwrap().snoozed_until, Some(snooze));
    let t = store
        .update_task(
            t.id,
            TaskPatch {
                assignee_id: Some(None),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(t.assignee_id, None);
}

#[test]
fn dates_must_be_within_1900_and_2200() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let new = |start, due| NewTask {
        title: "x".into(),
        start_date: start,
        due_date: due,
        ..Default::default()
    };
    for (start, due) in [
        (None, Some(d(2201, 1, 1))),
        (Some(d(1899, 12, 31)), None),
        (None, Some(NaiveDate::MAX)),
        (Some(NaiveDate::MIN), Some(d(2000, 1, 1))),
    ] {
        assert!(
            matches!(
                store.create_task(new(start, due)),
                Err(Error::Validation(_))
            ),
            "{start:?} {due:?}"
        );
    }
    let t = store
        .create_task(new(Some(d(1900, 1, 1)), Some(d(2200, 12, 31))))
        .unwrap();
    for patch in [
        TaskPatch {
            due_date: Some(Some(d(2300, 1, 1))),
            ..Default::default()
        },
        TaskPatch {
            start_date: Some(Some(d(1000, 1, 1))),
            ..Default::default()
        },
    ] {
        assert!(matches!(
            store.update_task(t.id, patch),
            Err(Error::Validation(_))
        ));
    }
    assert_eq!(store.task(t.id).unwrap(), t);
}

#[test]
fn exhausted_task_counters_are_a_validation_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store, "CX");
    let conn = rusqlite::Connection::open(dir.path().join("strata.db")).unwrap();
    conn.execute_batch(
        "UPDATE projects SET next_number = 4294967295;
         UPDATE settings SET value = '4294967295' WHERE key = 'general_next_number';",
    )
    .unwrap();
    for scope in [scope, Scope::General] {
        let r = store.create_task(NewTask {
            scope,
            title: "x".into(),
            ..Default::default()
        });
        assert!(matches!(r, Err(Error::Validation(_))), "{scope:?}: {r:?}");
    }
    let other = project(&mut store, "BB");
    let t = task(&mut store, other, "x");
    assert!(matches!(
        store.move_task_to_scope(t.id, scope, None),
        Err(Error::Validation(_))
    ));
}

#[test]
fn create_with_description_is_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path(), Origin::User).unwrap();
    let scope = Scope::General;
    let t = store
        .create_task(NewTask { scope, title: "T".into(), description_md: "d".into(), ..Default::default() })
        .unwrap();
    assert_eq!(store.task(t.id).unwrap().description_md, "d");
    store.undo().unwrap();
    assert!(store.task(t.id).is_err());
}
