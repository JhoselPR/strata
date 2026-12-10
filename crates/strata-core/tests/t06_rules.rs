use chrono::NaiveDate;
use strata_core::{
    Error, Id, MoveTo, NewCollection, NewProject, NewTask, Origin, PhaseRules, RequiredField,
    Scope, Store, Task, TaskPatch, Violation,
};

fn open(dir: &tempfile::TempDir) -> Store {
    // These tests name phases in Spanish.
    Store::open_with_locale(dir.path(), Origin::User, Some(strata_core::Locale::Es)).unwrap()
}

fn project(store: &mut Store) -> Scope {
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
    Scope::Project(p.id)
}

fn task_in(store: &mut Store, scope: Scope, phase: Id, t: &str) -> Task {
    store
        .create_task(NewTask {
            scope,
            title: t.into(),
            phase_id: Some(phase),
            ..Default::default()
        })
        .unwrap()
}

fn to(phase_id: Id) -> MoveTo {
    MoveTo {
        phase_id,
        before: None,
    }
}

#[test]
fn only_from_blocks_then_force_moves_and_records_override() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store);
    let ph = store.phases(scope).unwrap();
    let (todo, doing, done) = (ph[0].id, ph[1].id, ph[2].id);
    store
        .set_phase_rules(
            done,
            PhaseRules {
                only_from: vec![doing],
                ..Default::default()
            },
        )
        .unwrap();
    let t = task_in(&mut store, scope, todo, "a");
    let err = store.move_task(t.id, to(done), false).unwrap_err();
    match err {
        Error::RuleViolation(v) => assert_eq!(
            v,
            vec![Violation::OnlyFrom {
                allowed: vec!["En curso".into()]
            }]
        ),
        e => panic!("unexpected {e:?}"),
    }
    assert_eq!(store.task(t.id).unwrap().phase_id, todo);

    let moved = store.move_task(t.id, to(done), true).unwrap();
    assert_eq!(moved.phase_id, done);
    let ev = store
        .history(t.id)
        .unwrap()
        .into_iter()
        .find(|e| e.field == "rule_override")
        .expect("override recorded");
    assert_eq!(ev.origin, Origin::User);
    assert_eq!(ev.table, "tasks");
    assert!(ev.new.unwrap().to_string().contains("OnlyFrom"));

    // allowed path records no override
    let t2 = task_in(&mut store, scope, doing, "b");
    store.move_task(t2.id, to(done), false).unwrap();
    assert!(store
        .history(t2.id)
        .unwrap()
        .iter()
        .all(|e| e.field != "rule_override"));
}

#[test]
fn wip_limit_counts_other_tasks_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store);
    let ph = store.phases(scope).unwrap();
    let (todo, doing) = (ph[0].id, ph[1].id);
    store
        .set_phase_rules(
            doing,
            PhaseRules {
                wip_limit: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
    let in_doing = task_in(&mut store, scope, doing, "x");
    let other = task_in(&mut store, scope, todo, "y");
    let err = store.move_task(other.id, to(doing), false).unwrap_err();
    assert!(matches!(err, Error::RuleViolation(v) if v == vec![Violation::WipLimit { limit: 1 }]));
    // reordering inside the full phase is fine
    store.move_task(in_doing.id, to(doing), false).unwrap();
    // moving the only other task away frees the slot
    store.move_task(in_doing.id, to(todo), false).unwrap();
    store.move_task(other.id, to(doing), false).unwrap();
}

#[test]
fn required_due_date_blocks_without_date() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store);
    let ph = store.phases(scope).unwrap();
    store
        .set_phase_rules(
            ph[2].id,
            PhaseRules {
                required: vec![RequiredField::DueDate],
                ..Default::default()
            },
        )
        .unwrap();
    let t = task_in(&mut store, scope, ph[0].id, "a");
    let err = store.move_task(t.id, to(ph[2].id), false).unwrap_err();
    assert!(
        matches!(err, Error::RuleViolation(v) if v == vec![Violation::MissingField(RequiredField::DueDate)])
    );
    store
        .update_task(
            t.id,
            TaskPatch {
                due_date: Some(Some(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap())),
                ..Default::default()
            },
        )
        .unwrap();
    store.move_task(t.id, to(ph[2].id), false).unwrap();
}

#[test]
fn reorder_within_phase_ignores_rules() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store);
    let ph = store.phases(scope).unwrap();
    store
        .set_phase_rules(
            ph[0].id,
            PhaseRules {
                only_from: vec![ph[1].id],
                wip_limit: Some(1),
                required: vec![RequiredField::Assignee],
                ..Default::default()
            },
        )
        .unwrap();
    let a = task_in(&mut store, scope, ph[0].id, "a");
    let b = task_in(&mut store, scope, ph[0].id, "b");
    store
        .move_task(
            b.id,
            MoveTo {
                phase_id: ph[0].id,
                before: Some(a.id),
            },
            false,
        )
        .unwrap();
}

#[test]
fn deleting_phase_removes_it_from_only_from() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store);
    let ph = store.phases(scope).unwrap();
    store
        .set_phase_rules(
            ph[2].id,
            PhaseRules {
                only_from: vec![ph[0].id, ph[1].id],
                ..Default::default()
            },
        )
        .unwrap();
    store.delete_phase(ph[0].id, ph[1].id).unwrap();
    let after = store.phases(scope).unwrap();
    assert_eq!(after[1].rules.only_from, vec![ph[1].id]);
    let rules_events: Vec<_> = store
        .history(ph[2].id)
        .unwrap()
        .into_iter()
        .filter(|e| e.field == "rules")
        .collect();
    assert_eq!(rules_events.len(), 2, "set_phase_rules + delete_phase");
    let newest = &rules_events[0];
    assert_ne!(newest.group_id, rules_events[1].group_id);
    assert_eq!(
        newest.new.as_ref().unwrap()["only_from"],
        serde_json::json!([ph[1].id.to_string()])
    );
    // same write (undo group) as the phase deletion itself
    let deletion = store.history(ph[0].id).unwrap();
    assert_eq!(deletion[0].group_id, newest.group_id);
}

#[test]
fn no_rules_means_free_movement() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store);
    let ph = store.phases(scope).unwrap();
    let t = task_in(&mut store, scope, ph[0].id, "a");
    for p in [&ph[2], &ph[1], &ph[0], &ph[2]] {
        assert_eq!(
            store.move_task(t.id, to(p.id), false).unwrap().phase_id,
            p.id
        );
    }
    // General's raw-seeded phases (`{}` rules) load as empty rules
    let g = store.phases(Scope::General).unwrap();
    assert!(g.iter().all(|p| p.rules == PhaseRules::default()));
}

#[test]
fn set_phase_rules_validates() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store);
    let ph = store.phases(scope).unwrap();
    let general = store.phases(Scope::General).unwrap();
    let bad = |r: PhaseRules, store: &mut Store| {
        assert!(matches!(
            store.set_phase_rules(ph[0].id, r),
            Err(Error::Validation(_))
        ))
    };
    bad(
        PhaseRules {
            wip_limit: Some(0),
            ..Default::default()
        },
        &mut store,
    );
    bad(
        PhaseRules {
            only_from: vec![ph[0].id],
            ..Default::default()
        },
        &mut store,
    );
    bad(
        PhaseRules {
            only_from: vec![general[0].id],
            ..Default::default()
        },
        &mut store,
    );
}
