use kanstra_core::{
    DependencyKind, Error, Id, NewCollection, NewDependency, NewProject, NewTask, Origin, Scope,
    Store, Task, TaskPatch,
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

#[test]
fn labels_mapped_by_name_ignoring_case_and_accents() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = project(&mut store, "AA");
    let b = project(&mut store, "BB");
    let la = store.create_label(a, "Diseño", "#112233").unwrap();
    let lb = store.create_label(b, "diseno", "#445566").unwrap();
    let t = task(&mut store, a, "x");
    store
        .update_task(
            t.id,
            TaskPatch {
                label_ids: Some(vec![la.id]),
                ..Default::default()
            },
        )
        .unwrap();
    let moved = store.move_task_to_scope(t.id, b, None).unwrap();
    assert_eq!(moved.label_ids, vec![lb.id]);
}

#[test]
fn unmatched_labels_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = project(&mut store, "AA");
    let b = project(&mut store, "BB");
    let l1 = store.create_label(a, "solo aqui", "#112233").unwrap();
    let l2 = store.create_label(a, "comun", "#112233").unwrap();
    let c = store.create_label(b, "COMÚN", "#112233").unwrap();
    let t = task(&mut store, a, "x");
    store
        .update_task(
            t.id,
            TaskPatch {
                label_ids: Some(vec![l1.id, l2.id]),
                ..Default::default()
            },
        )
        .unwrap();
    let moved = store.move_task_to_scope(t.id, b, None).unwrap();
    assert_eq!(moved.label_ids, vec![c.id]);
}

#[test]
fn task_dependencies_become_external_both_directions() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = project(&mut store, "AA");
    let b = project(&mut store, "BB");
    let t = task(&mut store, a, "Mover");
    let blocker = task(&mut store, a, "Bloqueo");
    let blocked = task(&mut store, a, "Bloqueada");
    store
        .add_dependency(
            t.id,
            NewDependency::Task {
                task_id: blocker.id,
            },
        )
        .unwrap();
    store
        .add_dependency(blocked.id, NewDependency::Task { task_id: t.id })
        .unwrap();
    let person = store.create_person("Ana", "#112233").unwrap();
    store
        .add_dependency(
            t.id,
            NewDependency::Person {
                person_id: person.id,
                note: String::new(),
            },
        )
        .unwrap();

    store.move_task_to_scope(t.id, b, None).unwrap();

    let own = store.dependencies(t.id).unwrap();
    assert_eq!(own[0].dep.kind, DependencyKind::External);
    assert_eq!(own[0].dep.target_task_id, None);
    assert_eq!(own[0].dep.text.as_deref(), Some("AA-2 Bloqueo"));
    assert_eq!(own[1].dep.kind, DependencyKind::Person);
    let other = store.dependencies(blocked.id).unwrap();
    assert_eq!(other[0].dep.kind, DependencyKind::External);
    assert_eq!(other[0].dep.text.as_deref(), Some("AA-1 Mover"));
    assert_eq!(other[0].label, "AA-1 Mover");
}

#[test]
fn gets_new_number_in_target_scope() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = project(&mut store, "AA");
    let b = project(&mut store, "BB");
    task(&mut store, b, "b1");
    let last = task(&mut store, b, "b2");
    let t = task(&mut store, a, "x");
    let t2 = task(&mut store, a, "y");
    let phases = store.phases(b).unwrap();
    let moved = store.move_task_to_scope(t.id, b, None).unwrap();
    assert_eq!(moved.scope, b);
    assert_eq!(moved.number, 3);
    assert_eq!(store.display_id(&moved).unwrap(), "BB-3");
    assert_eq!(moved.phase_id, phases[0].id);
    assert!(moved.sort > last.sort);
    // The old number is not reused.
    let t3 = task(&mut store, a, "z");
    assert_eq!((t2.number, t3.number), (2, 3));
    // Explicit phase of the target; bad phase / same scope / unknown project fail.
    let ok = store
        .move_task_to_scope(t2.id, b, Some(phases[2].id))
        .unwrap();
    assert_eq!(ok.phase_id, phases[2].id);
    let wrong = store.phases(a).unwrap()[0].id;
    assert!(matches!(
        store.move_task_to_scope(t3.id, b, Some(wrong)),
        Err(Error::Validation(_))
    ));
    assert!(matches!(
        store.move_task_to_scope(t3.id, a, None),
        Err(Error::Validation(_))
    ));
    assert!(matches!(
        store.move_task_to_scope(t3.id, Scope::Project(Id::new()), None),
        Err(Error::NotFound { .. })
    ));
}

#[test]
fn general_to_project_and_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = project(&mut store, "AA");
    let g = task(&mut store, Scope::General, "g1");
    let moved = store.move_task_to_scope(g.id, a, None).unwrap();
    assert_eq!(store.display_id(&moved).unwrap(), "AA-1");
    let back = store
        .move_task_to_scope(g.id, Scope::General, None)
        .unwrap();
    assert_eq!(store.display_id(&back).unwrap(), "GEN-2");
    assert_eq!(store.task_by_display_id("gen-2").unwrap().id, g.id);
    assert!(store
        .history(g.id)
        .unwrap()
        .iter()
        .any(|e| e.field == "scope"));
}

#[test]
fn move_when_both_number_pairs_are_occupied_is_replayable() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = project(&mut store, "AA");
    let b = project(&mut store, "BB");
    let first = task(&mut store, a, "a1");
    for i in 2..=5 {
        task(&mut store, a, &format!("a{i}"));
    }
    task(&mut store, b, "b1");
    task(&mut store, b, "b2");
    // (BB, 1) is taken and so is (AA, 3): both orders of a plain swap would collide.
    let moved = store.move_task_to_scope(first.id, b, None).unwrap();
    assert_eq!(store.display_id(&moved).unwrap(), "BB-3");
    // Events, oldest first: the number/scope sequence must be safe to replay.
    let mut seq: Vec<(String, String)> = store
        .history(first.id)
        .unwrap()
        .into_iter()
        .filter(|e| e.field == "number" || e.field == "scope")
        .filter(|e| e.old.is_some())
        .map(|e| (e.field, e.new.unwrap().to_string()))
        .collect();
    seq.reverse();
    let fields: Vec<&str> = seq.iter().map(|(f, _)| f.as_str()).collect();
    assert_eq!(fields, ["number", "scope", "number"]);
    assert_eq!(seq[0].1, "0");
    assert_eq!(seq[2].1, "3");
}
