use strata_core::{Event, MoveTo, NewDependency, NewTask, Origin, Scope, Store};

fn open(dir: &tempfile::TempDir) -> Store {
    Store::open(dir.path(), Origin::User).unwrap()
}

fn task(store: &mut Store, title: &str) -> strata_core::Task {
    store
        .create_task(NewTask {
            scope: Scope::General,
            title: title.into(),
            ..Default::default()
        })
        .unwrap()
}

fn has(events: &[Event], table: &str, field: &str) -> usize {
    events
        .iter()
        .filter(|e| e.table == table && e.field == field)
        .count()
}

#[test]
fn history_includes_checklist_and_dependencies() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let t = task(&mut store, "T");
    let item = store.add_checklist_item(t.id, "paso").unwrap();
    store.set_checklist_done(item.id, true).unwrap();
    let dep = store
        .add_dependency(t.id, NewDependency::External { text: "ext".into() })
        .unwrap();
    store.set_dependency_resolved(dep.id, true).unwrap();

    let events = store.task_history(t.id).unwrap();
    assert_eq!(has(&events, "tasks", "*"), 1);
    assert_eq!(has(&events, "checklist_items", "*"), 1);
    assert_eq!(has(&events, "checklist_items", "done"), 1);
    assert_eq!(has(&events, "dependencies", "*"), 1);
    assert_eq!(has(&events, "dependencies", "resolved_manual"), 1);
    // Most recent first: the dependency resolution comes before the task creation.
    assert_eq!(events[0].field, "resolved_manual");
    assert_eq!(events.last().unwrap().table, "tasks");
}

#[test]
fn history_keeps_removed_children() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let t = task(&mut store, "T");
    let item = store.add_checklist_item(t.id, "paso").unwrap();
    store.remove_checklist_item(item.id).unwrap();
    assert!(store.checklist(t.id).unwrap().is_empty());
    let events = store.task_history(t.id).unwrap();
    let rows: Vec<&Event> = events
        .iter()
        .filter(|e| e.table == "checklist_items" && e.field == "*")
        .collect();
    assert_eq!(rows.len(), 2);
    assert!(rows[0].new.is_none() && rows[0].old.is_some()); // removal, newest
    assert!(rows[1].old.is_none() && rows[1].new.is_some()); // creation
}

#[test]
fn history_shows_automatic_resolution() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = task(&mut store, "A");
    let b = task(&mut store, "B");
    store
        .add_dependency(a.id, NewDependency::Task { task_id: b.id })
        .unwrap();
    let done = store
        .phases(Scope::General)
        .unwrap()
        .iter()
        .find(|p| p.done)
        .unwrap()
        .id;
    store
        .move_task(
            b.id,
            MoveTo {
                phase_id: done,
                before: None,
            },
            false,
        )
        .unwrap();
    let events = store.task_history(a.id).unwrap();
    let moved = events
        .iter()
        .find(|e| e.entity_id == b.id && e.field == "phase_id")
        .expect("B's phase change appears in A's history");
    assert_eq!(moved.table, "tasks");
    // B's creation predates the dependency and must not leak in.
    assert!(!events.iter().any(|e| e.entity_id == b.id && e.field == "*"));
}
