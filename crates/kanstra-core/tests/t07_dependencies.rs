use kanstra_core::{
    DependencyKind, Error, Id, MoveTo, NewCollection, NewDependency, NewProject, NewTask, Origin,
    PhaseRules, Scope, Store, Task, TaskPatch, Violation,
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

fn task(store: &mut Store, scope: Scope, t: &str) -> Task {
    store
        .create_task(NewTask {
            scope,
            title: t.into(),
            ..Default::default()
        })
        .unwrap()
}

fn on_task(target: &Task) -> NewDependency {
    NewDependency::Task { task_id: target.id }
}

fn to(phase_id: Id) -> MoveTo {
    MoveTo {
        phase_id,
        before: None,
    }
}

#[test]
fn checklist_add_toggle_edit_reorder_remove() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let t = task(&mut store, Scope::General, "T");
    let a = store.add_checklist_item(t.id, " a ").unwrap();
    let b = store.add_checklist_item(t.id, "b").unwrap();
    let c = store.add_checklist_item(t.id, "c").unwrap();
    assert_eq!(a.text, "a");
    assert!(!a.done);
    assert!(store.add_checklist_item(t.id, "  ").is_err());

    assert!(store.set_checklist_done(b.id, true).unwrap().done);
    assert_eq!(store.update_checklist_text(c.id, "cc").unwrap().text, "cc");
    store.reorder_checklist_item(c.id, 0).unwrap();
    let texts: Vec<_> = store
        .checklist(t.id)
        .unwrap()
        .into_iter()
        .map(|i| (i.text, i.done))
        .collect();
    assert_eq!(
        texts,
        [
            ("cc".into(), false),
            ("a".into(), false),
            ("b".into(), true)
        ]
    );
    store.remove_checklist_item(a.id).unwrap();
    assert_eq!(store.checklist(t.id).unwrap().len(), 2);
    assert!(matches!(
        store.remove_checklist_item(a.id),
        Err(Error::NotFound {
            kind: "checklist_items",
            ..
        })
    ));
}

#[test]
fn task_dependency_resolves_when_target_done_and_reopens_when_moved_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store, "CX");
    let ph = store.phases(scope).unwrap();
    let done = ph.iter().find(|p| p.done).unwrap().id;
    let first = ph[0].id;
    let a = task(&mut store, scope, "A");
    let b = task(&mut store, scope, "Bloqueo");
    let dep = store.add_dependency(a.id, on_task(&b)).unwrap();
    assert_eq!(dep.kind, DependencyKind::Task);
    assert_eq!(dep.target_task_id, Some(b.id));

    let view = &store.dependencies(a.id).unwrap()[0];
    assert!(!view.resolved);
    assert_eq!(view.label, format!("CX-{} Bloqueo", b.number));
    assert_eq!(store.pending_dependency_count(a.id).unwrap(), 1);

    store.move_task(b.id, to(done), false).unwrap();
    assert!(store.dependencies(a.id).unwrap()[0].resolved);
    assert_eq!(store.pending_dependency_count(a.id).unwrap(), 0);

    store.move_task(b.id, to(first), false).unwrap();
    assert!(!store.dependencies(a.id).unwrap()[0].resolved);
    assert_eq!(store.pending_dependency_count(a.id).unwrap(), 1);

    // Resolved is computed, never set by hand.
    assert!(matches!(
        store.set_dependency_resolved(dep.id, true),
        Err(Error::Validation(_))
    ));
}

#[test]
fn direct_and_indirect_cycles_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store, "CX");
    let a = task(&mut store, scope, "A");
    let b = task(&mut store, scope, "B");
    let c = task(&mut store, scope, "C");
    store.add_dependency(a.id, on_task(&b)).unwrap();
    assert!(matches!(
        store.add_dependency(b.id, on_task(&a)),
        Err(Error::DependencyCycle)
    ));
    store.add_dependency(b.id, on_task(&c)).unwrap();
    assert!(matches!(
        store.add_dependency(c.id, on_task(&a)),
        Err(Error::DependencyCycle)
    ));
    // Nothing was written by the rejected attempts.
    assert!(store.dependencies(c.id).unwrap().is_empty());
    assert!(store.dependencies(b.id).unwrap().len() == 1);
}

#[test]
fn self_dependency_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = task(&mut store, Scope::General, "A");
    assert!(matches!(
        store.add_dependency(a.id, on_task(&a)),
        Err(Error::Validation(_))
    ));
}

#[test]
fn cross_scope_task_dependency_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let one = project(&mut store, "CX");
    let two = project(&mut store, "DY");
    let a = task(&mut store, one, "A");
    let b = task(&mut store, two, "B");
    let g = task(&mut store, Scope::General, "G");
    assert!(matches!(
        store.add_dependency(a.id, on_task(&b)),
        Err(Error::Validation(_))
    ));
    assert!(matches!(
        store.add_dependency(a.id, on_task(&g)),
        Err(Error::Validation(_))
    ));
}

#[test]
fn person_dependency_resolved_manually() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = task(&mut store, Scope::General, "A");
    let ana = store.create_person("Ana", "#112233").unwrap();
    let p = store
        .add_dependency(
            a.id,
            NewDependency::Person {
                person_id: ana.id,
                note: "el diseño".into(),
            },
        )
        .unwrap();
    store
        .add_dependency(
            a.id,
            NewDependency::External {
                text: "Aprobación legal".into(),
            },
        )
        .unwrap();
    let views = store.dependencies(a.id).unwrap();
    assert_eq!(views[0].label, "Ana");
    assert_eq!(views[1].label, "Aprobación legal");
    assert_eq!(store.pending_dependency_count(a.id).unwrap(), 2);

    let d = store.set_dependency_resolved(p.id, true).unwrap();
    assert!(d.resolved_manual);
    assert!(store.dependencies(a.id).unwrap()[0].resolved);
    assert_eq!(store.pending_dependency_count(a.id).unwrap(), 1);

    store.remove_dependency(p.id).unwrap();
    assert_eq!(store.dependencies(a.id).unwrap().len(), 1);
    assert!(store
        .add_dependency(a.id, NewDependency::External { text: " ".into() })
        .is_err());
}

#[test]
fn block_pending_deps_rule_reports_count() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store, "CX");
    let ph = store.phases(scope).unwrap();
    let done = ph.iter().find(|p| p.done).unwrap().id;
    store
        .set_phase_rules(
            done,
            PhaseRules {
                block_pending_deps: true,
                ..Default::default()
            },
        )
        .unwrap();
    let a = task(&mut store, scope, "A");
    let b = task(&mut store, scope, "B");
    store.add_dependency(a.id, on_task(&b)).unwrap();
    store
        .add_dependency(a.id, NewDependency::External { text: "x".into() })
        .unwrap();
    match store.move_task(a.id, to(done), false) {
        Err(Error::RuleViolation(v)) => assert_eq!(v, [Violation::PendingDependencies(2)]),
        other => panic!("expected violation, got {other:?}"),
    }
    // No pending deps: the move goes through.
    let free = task(&mut store, scope, "libre");
    store.move_task(free.id, to(done), false).unwrap();
    // Force overrides.
    store.move_task(a.id, to(done), true).unwrap();
}

#[test]
fn delete_person_unassigns_and_converts_dependencies() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let ana = store.create_person("Ana", "#112233").unwrap();
    let a = task(&mut store, Scope::General, "A");
    let b = task(&mut store, Scope::General, "B");
    store
        .update_task(
            a.id,
            TaskPatch {
                assignee_id: Some(Some(ana.id)),
                ..Default::default()
            },
        )
        .unwrap();
    let dep = store
        .add_dependency(
            b.id,
            NewDependency::Person {
                person_id: ana.id,
                note: "los datos".into(),
            },
        )
        .unwrap();
    store.set_dependency_resolved(dep.id, true).unwrap();

    store.delete_person(ana.id).unwrap();

    assert_eq!(store.task(a.id).unwrap().assignee_id, None);
    assert!(store.list_people().unwrap().is_empty());
    let view = &store.dependencies(b.id).unwrap()[0];
    assert_eq!(view.dep.kind, DependencyKind::External);
    assert_eq!(view.dep.person_id, None);
    assert_eq!(view.dep.text.as_deref(), Some("Ana: los datos"));
    assert_eq!(view.label, "Ana: los datos");
    assert!(view.resolved);
    assert!(matches!(
        store.delete_person(ana.id),
        Err(Error::NotFound { kind: "people", .. })
    ));
}
