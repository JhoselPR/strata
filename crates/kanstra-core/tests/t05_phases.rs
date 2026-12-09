use kanstra_core::{Error, NewCollection, NewProject, NewTask, Origin, PhasePatch, Scope, Store};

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

fn task_in(
    store: &mut Store,
    scope: Scope,
    phase: kanstra_core::Id,
    t: &str,
) -> kanstra_core::Task {
    store
        .create_task(NewTask {
            scope,
            title: t.into(),
            phase_id: Some(phase),
            ..Default::default()
        })
        .unwrap()
}

#[test]
fn delete_phase_moves_tasks_to_target() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let cx = project(&mut store, "CX");
    let ph = store.phases(cx).unwrap();
    let (a, b) = (ph[0].id, ph[1].id);
    let t0 = task_in(&mut store, cx, b, "existente");
    let t1 = task_in(&mut store, cx, a, "uno");
    let t2 = task_in(&mut store, cx, a, "dos");
    let conn = rusqlite::Connection::open(dir.path().join("kanstra.db")).unwrap();
    conn.execute(
        "UPDATE tasks SET archived_at = '2026-01-01T00:00:00.000Z' WHERE id = ?1",
        [t2.id],
    )
    .unwrap();
    drop(conn);
    store.delete_phase(a, b).unwrap();
    assert_eq!(store.phases(cx).unwrap().len(), 2);
    let moved: Vec<_> = [t0.id, t1.id, t2.id]
        .iter()
        .map(|i| store.task(*i).unwrap())
        .collect();
    assert!(moved.iter().all(|t| t.phase_id == b));
    assert!(moved[0].sort < moved[1].sort && moved[1].sort < moved[2].sort);
}

#[test]
fn cannot_delete_last_phase() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let cx = project(&mut store, "CX");
    let ph = store.phases(cx).unwrap();
    store.delete_phase(ph[0].id, ph[1].id).unwrap();
    store.delete_phase(ph[1].id, ph[2].id).unwrap();
    assert!(matches!(
        store.delete_phase(ph[2].id, ph[2].id),
        Err(Error::Validation(_))
    ));
    assert_eq!(store.phases(cx).unwrap().len(), 1);
}

#[test]
fn delete_phase_rejects_target_in_other_scope() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let cx = project(&mut store, "CX");
    let a = store.phases(cx).unwrap()[0].id;
    let g = store.phases(Scope::General).unwrap()[0].id;
    assert!(matches!(
        store.delete_phase(a, g),
        Err(Error::Validation(_))
    ));
    assert!(matches!(
        store.delete_phase(a, a),
        Err(Error::Validation(_))
    ));
    assert_eq!(store.phases(cx).unwrap().len(), 3);
}

#[test]
fn reorder_phase_changes_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let ph = store.phases(Scope::General).unwrap();
    store.reorder_phase(ph[2].id, 0).unwrap();
    let ids: Vec<_> = store
        .phases(Scope::General)
        .unwrap()
        .iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(ids, vec![ph[2].id, ph[0].id, ph[1].id]);
    let n = store
        .create_phase(Scope::General, "Revisión", "#A855F7")
        .unwrap();
    assert_eq!(
        store.phases(Scope::General).unwrap().last().unwrap().id,
        n.id
    );
    assert!(store
        .create_phase(Scope::General, " REVISION ", "#A855F7")
        .is_err());
}

#[test]
fn rename_phase_records_event() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let p = store.phases(Scope::General).unwrap()[0].clone();
    let u = store
        .update_phase(
            p.id,
            PhasePatch {
                name: Some("Pendiente".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(u.name, "Pendiente");
    let ev = store.history(p.id).unwrap();
    assert!(ev.iter().any(|e| e.field == "name"
        && e.new == Some(serde_json::json!("Pendiente"))
        && e.origin == Origin::User));
}
