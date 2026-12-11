use strata_core::{
    DependencyKind, Error, Id, MoveTo, NewCollection, NewDependency, NewProject, NewTask, Origin,
    PhaseRules, ProjectPatch, Scope, Store, Task, TaskPatch,
};

fn open(dir: &tempfile::TempDir) -> Store {
    Store::open(dir.path(), Origin::User).unwrap()
}

fn collection(store: &mut Store, name: &str) -> Id {
    store
        .create_collection(NewCollection {
            name: name.into(),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap()
        .id
}

fn project_in(store: &mut Store, col: Id, key: &str) -> (Id, Scope) {
    let p = store
        .create_project(NewProject {
            collection_id: col,
            name: format!("Proyecto {key}"),
            key: key.into(),
            symbol: "rocket".into(),
        })
        .unwrap();
    (p.id, Scope::Project(p.id))
}

fn project(store: &mut Store, key: &str) -> (Id, Scope) {
    let c = collection(store, &format!("Col {key}"));
    project_in(store, c, key)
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

fn on(t: &Task) -> NewDependency {
    NewDependency::Task { task_id: t.id }
}

#[test]
fn archived_project_hidden_and_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (pid, scope) = project(&mut store, "CX");
    let (_, other) = project(&mut store, "DD");
    let t = task(&mut store, scope, "A");
    let item = store.add_checklist_item(t.id, "paso").unwrap();
    let dep = store
        .add_dependency(t.id, NewDependency::External { text: "x".into() })
        .unwrap();
    let label = store.create_label(scope, "bug", "#112233").unwrap();
    let phase = store.phases(scope).unwrap()[0].id;
    let loose = task(&mut store, other, "suelta");

    store.archive_project(pid).unwrap();
    assert!(store.project(pid).unwrap().archived_at.is_some());
    assert!(store
        .list_projects(false)
        .unwrap()
        .iter()
        .all(|p| p.id != pid));
    assert!(store
        .list_projects(true)
        .unwrap()
        .iter()
        .any(|p| p.id == pid));

    let archived = |r: Result<_, Error>| matches!(r, Err(Error::Archived));
    assert!(archived(store.archive_project(pid).map(drop)));
    assert!(archived(
        store
            .update_project(
                pid,
                ProjectPatch {
                    name: Some("N".into()),
                    ..Default::default()
                }
            )
            .map(drop)
    ));
    assert!(archived(store.set_project_pinned(pid, true).map(drop)));
    let col2 = collection(&mut store, "Otra");
    assert!(archived(
        store.move_project_to_collection(pid, col2).map(drop)
    ));
    assert!(archived(
        store
            .update_task(
                t.id,
                TaskPatch {
                    title: Some("B".into()),
                    ..Default::default()
                }
            )
            .map(drop)
    ));
    assert!(archived(
        store
            .create_task(NewTask {
                scope,
                title: "n".into(),
                ..Default::default()
            })
            .map(drop)
    ));
    assert!(archived(
        store
            .move_task(
                t.id,
                MoveTo {
                    phase_id: phase,
                    before: None
                },
                false
            )
            .map(drop)
    ));
    assert!(archived(store.add_checklist_item(t.id, "otro").map(drop)));
    assert!(archived(store.set_checklist_done(item.id, true).map(drop)));
    assert!(archived(store.remove_checklist_item(item.id)));
    assert!(archived(
        store
            .add_dependency(t.id, NewDependency::External { text: "y".into() })
            .map(drop)
    ));
    assert!(archived(store.remove_dependency(dep.id)));
    assert!(archived(
        store.create_phase(scope, "Nueva", "#445566").map(drop)
    ));
    assert!(archived(store.reorder_phase(phase, 1)));
    assert!(archived(
        store
            .set_phase_rules(phase, PhaseRules::default())
            .map(drop)
    ));
    assert!(archived(
        store.create_label(scope, "otra", "#112233").map(drop)
    ));
    assert!(archived(
        store
            .update_label(label.id, Some("z".into()), None)
            .map(drop)
    ));
    assert!(archived(store.archive_task(t.id, false).map(drop)));
    assert!(archived(store.restore_task(t.id).map(drop)));
    assert!(archived(store.delete_task_permanently(t.id)));
    // moving INTO an archived project, and out of it
    assert!(archived(
        store.move_task_to_scope(loose.id, scope, None).map(drop)
    ));
    assert!(archived(
        store.move_task_to_scope(t.id, other, None).map(drop)
    ));

    // restoring makes it writable again
    store.restore_project(pid).unwrap();
    assert!(store
        .list_projects(false)
        .unwrap()
        .iter()
        .any(|p| p.id == pid));
    store.add_checklist_item(t.id, "otro").unwrap();
    store.move_task_to_scope(loose.id, scope, None).unwrap();
}

#[test]
fn archive_task_with_dependents_requires_force() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (_, scope) = project(&mut store, "CX");
    let a = task(&mut store, scope, "A");
    let b = task(&mut store, scope, "B");
    let c = task(&mut store, scope, "C");
    store.add_dependency(b.id, on(&a)).unwrap();
    store.add_dependency(c.id, on(&a)).unwrap();
    let before = store.history(a.id).unwrap().len();
    match store.archive_task(a.id, false) {
        Err(Error::HasDependents(mut ids)) => {
            ids.sort();
            let mut want = vec![b.id, c.id];
            want.sort();
            assert_eq!(ids, want);
        }
        other => panic!("{other:?}"),
    }
    assert!(store.task(a.id).unwrap().archived_at.is_none());
    assert_eq!(store.history(a.id).unwrap().len(), before);

    // archived dependents do not count
    store.archive_task(b.id, false).unwrap();
    store.archive_task(c.id, false).unwrap();
    let t = store.archive_task(a.id, false).unwrap();
    assert!(t.archived_at.is_some());

    // force archives despite active dependents
    let d = task(&mut store, scope, "D");
    let e = task(&mut store, scope, "E");
    store.add_dependency(e.id, on(&d)).unwrap();
    assert!(store
        .archive_task(d.id, true)
        .unwrap()
        .archived_at
        .is_some());
    // restore
    let r = store.restore_task(d.id).unwrap();
    assert!(r.archived_at.is_none());
}

#[test]
fn delete_requires_archived() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (_, scope) = project(&mut store, "CX");
    let a = task(&mut store, scope, "A");
    assert!(matches!(
        store.delete_task_permanently(a.id),
        Err(Error::NotArchived)
    ));
    assert!(store.task(a.id).is_ok());
    store.archive_task(a.id, false).unwrap();
    store.delete_task_permanently(a.id).unwrap();
    assert!(matches!(store.task(a.id), Err(Error::NotFound { .. })));
    // the number is never reused
    let b = task(&mut store, scope, "B");
    assert_eq!(b.number, a.number + 1);
}

#[test]
fn delete_task_converts_dependents_to_external() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (_, scope) = project(&mut store, "CX");
    let a = task(&mut store, scope, "Base");
    let b = task(&mut store, scope, "Otra");
    let dependent = task(&mut store, scope, "Dependiente");
    let incoming = store.add_dependency(dependent.id, on(&a)).unwrap();
    store.add_dependency(a.id, on(&b)).unwrap();
    store.add_checklist_item(a.id, "paso").unwrap();
    let item_id = store.checklist(a.id).unwrap()[0].id;
    let label = format!("CX-{} Base", a.number);

    store.archive_task(a.id, true).unwrap();
    store.delete_task_permanently(a.id).unwrap();

    let views = store.dependencies(dependent.id).unwrap();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].dep.id, incoming.id);
    assert_eq!(views[0].dep.kind, DependencyKind::External);
    assert_eq!(views[0].dep.target_task_id, None);
    assert_eq!(views[0].dep.text.as_deref(), Some(label.as_str()));
    assert!(store.checklist(a.id).unwrap().is_empty());
    assert!(store
        .history(item_id)
        .unwrap()
        .iter()
        .any(|e| e.new.is_none()));
    // the other task is untouched
    assert!(store.task(b.id).is_ok());
}

#[test]
fn delete_nonempty_collection_requires_target() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = collection(&mut store, "A");
    let b = collection(&mut store, "B");
    let (p1, _) = project_in(&mut store, a, "AA");
    let (p2, _) = project_in(&mut store, a, "BB");
    let (p3, _) = project_in(&mut store, b, "CC");
    store.archive_project(p2).unwrap(); // archived projects count

    assert!(matches!(
        store.delete_collection(a, None),
        Err(Error::CollectionNotEmpty)
    ));
    assert!(matches!(
        store.delete_collection(a, Some(a)),
        Err(Error::Validation(_))
    ));
    assert!(matches!(
        store.delete_collection(a, Some(Id::new())),
        Err(Error::NotFound { .. })
    ));
    assert_eq!(store.list_collections().unwrap().len(), 2);

    store.delete_collection(a, Some(b)).unwrap();
    assert_eq!(store.list_collections().unwrap().len(), 1);
    let ps = store.list_projects(true).unwrap();
    let order: Vec<Id> = ps
        .iter()
        .filter(|p| p.collection_id == b)
        .map(|p| p.id)
        .collect();
    assert_eq!(order, vec![p3, p1, p2]);
    assert!(store.project(p2).unwrap().archived_at.is_some());

    // an empty collection deletes without target
    let empty = collection(&mut store, "Vacía");
    store.delete_collection(empty, None).unwrap();
    assert!(matches!(
        store.delete_collection(empty, None),
        Err(Error::NotFound { .. })
    ));
}

#[test]
fn list_archived_filters_by_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (p1, s1) = project(&mut store, "AA");
    let (p2, s2) = project(&mut store, "BB");
    let (p3, _) = project(&mut store, "CC");
    let t1 = task(&mut store, s1, "uno");
    let t2 = task(&mut store, s2, "dos");
    let _live = task(&mut store, s2, "viva");
    store.archive_task(t1.id, false).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    store.archive_task(t2.id, false).unwrap();
    store.archive_project(p3).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    store.archive_project(p1).unwrap();

    let all = store.list_archived(None).unwrap();
    let ids: Vec<Id> = all.projects.iter().map(|p| p.id).collect();
    assert_eq!(ids, vec![p1, p3]); // newest archive first
    let tids: Vec<Id> = all.tasks.iter().map(|t| t.id).collect();
    assert_eq!(tids, vec![t2.id, t1.id]);

    let some = store.list_archived(Some(p2)).unwrap();
    assert!(some.projects.is_empty());
    assert_eq!(some.tasks.len(), 1);
    assert_eq!(some.tasks[0].id, t2.id);
    let none = store.list_archived(Some(p1)).unwrap();
    assert_eq!(none.tasks.len(), 1);
    assert_eq!(none.tasks[0].id, t1.id);
}

#[test]
fn wip_limit_ignores_archived_tasks() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (_, scope) = project(&mut store, "CX");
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
    let in_doing = task(&mut store, scope, "x");
    store
        .move_task(
            in_doing.id,
            MoveTo {
                phase_id: doing,
                before: None,
            },
            false,
        )
        .unwrap();
    let other = task(&mut store, scope, "y");
    let to = MoveTo {
        phase_id: doing,
        before: None,
    };
    assert!(matches!(
        store.move_task(other.id, to, false),
        Err(Error::RuleViolation(_))
    ));
    store.archive_task(in_doing.id, false).unwrap();
    store.move_task(other.id, to, false).unwrap();
    assert_eq!(store.task(other.id).unwrap().phase_id, doing);
    let _ = todo;
}

#[test]
fn archived_projects_reads_no_tasks() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (pid, scope) = project(&mut store, "CX");
    let (_, other) = project(&mut store, "DD");
    let t = task(&mut store, other, "suelta");
    let _ = scope;
    store.archive_task(t.id, false).unwrap();
    store.archive_project(pid).unwrap();
    let got = store.archived_projects().unwrap();
    assert_eq!(got.iter().map(|p| p.id).collect::<Vec<_>>(), vec![pid]);
}
