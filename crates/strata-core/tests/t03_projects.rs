use strata_core::{
    Error, Fact, Link, NewCollection, NewProject, Origin, ProjectPatch, Scope, Store,
};
use serde_json::json;

fn open(dir: &tempfile::TempDir) -> Store {
    // These tests name phases in Spanish.
    Store::open_with_locale(dir.path(), Origin::User, Some(strata_core::Locale::Es)).unwrap()
}

fn collection(store: &mut Store, name: &str) -> strata_core::Collection {
    store
        .create_collection(NewCollection {
            name: name.into(),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap()
}

fn new_project(c: &strata_core::Collection, name: &str, key: &str) -> NewProject {
    NewProject {
        collection_id: c.id,
        name: name.into(),
        key: key.into(),
        symbol: "rocket".into(),
    }
}

fn check_defaults(phases: &[strata_core::Phase]) {
    let names: Vec<_> = phases.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Por hacer", "En curso", "Hecho"]);
    let colors: Vec<_> = phases.iter().map(|p| p.color.as_str()).collect();
    assert_eq!(colors, ["#9CA3AF", "#3B82F6", "#22C55E"]);
    let done: Vec<_> = phases.iter().map(|p| p.done).collect();
    assert_eq!(done, [false, false, true]);
    assert!(phases
        .iter()
        .all(|p| !p.hidden && p.rules == strata_core::PhaseRules::default()));
}

#[test]
fn create_project_has_default_phases_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c = collection(&mut store, "Trabajo");
    let p = store
        .create_project(new_project(&c, "Calculadora", "CX"))
        .unwrap();
    assert_eq!(p.next_number, 1);
    assert!(!p.pinned && p.archived_at.is_none());
    let phases = store.phases(Scope::Project(p.id)).unwrap();
    check_defaults(&phases);
    assert!(phases.iter().all(|x| x.scope == Scope::Project(p.id)));
    // The whole creation is a single undo group.
    let conn = rusqlite::Connection::open(dir.path().join("strata.db")).unwrap();
    let groups: i64 = conn
        .query_row("SELECT COUNT(*) FROM undo_groups", [], |r| r.get(0))
        .unwrap();
    assert_eq!(groups, 2); // collection + project
}

#[test]
fn general_scope_has_default_phases_on_open() {
    let dir = tempfile::tempdir().unwrap();
    let store = open(&dir);
    check_defaults(&store.phases(Scope::General).unwrap());
    assert_eq!(
        store.get_setting::<u32>("general_next_number").unwrap(),
        Some(1)
    );
    // System data: no events, no undo groups; reopening does not duplicate.
    drop(store);
    let store = open(&dir);
    assert_eq!(store.phases(Scope::General).unwrap().len(), 3);
    let conn = rusqlite::Connection::open(dir.path().join("strata.db")).unwrap();
    for table in ["events", "undo_groups"] {
        let n: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0, "{table}");
    }
}

#[test]
fn key_is_uppercased_and_validated() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c = collection(&mut store, "Trabajo");
    let p = store.create_project(new_project(&c, "A", "cx")).unwrap();
    assert_eq!(p.key, "CX");
    for bad in ["C", "ABCDE", "C1", "GEN", "gen", "", "Ñu"] {
        let err = store.create_project(new_project(&c, "B", bad));
        assert!(matches!(err, Err(Error::InvalidKey(_))), "{bad}: {err:?}");
    }
}

#[test]
fn duplicate_key_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c = collection(&mut store, "Trabajo");
    store.create_project(new_project(&c, "A", "CX")).unwrap();
    let err = store.create_project(new_project(&c, "B", "cx"));
    assert!(matches!(err, Err(Error::DuplicateKey(_))), "{err:?}");
    assert_eq!(store.list_projects(true).unwrap().len(), 1);
}

#[test]
fn pinned_projects_list_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c = collection(&mut store, "Trabajo");
    let a = store.create_project(new_project(&c, "A", "AA")).unwrap();
    let b = store.create_project(new_project(&c, "B", "BB")).unwrap();
    let d = store.create_project(new_project(&c, "D", "DD")).unwrap();
    let ids = |s: &Store| {
        s.list_projects(false)
            .unwrap()
            .iter()
            .map(|p| p.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&store), [a.id, b.id, d.id]);
    store.set_project_pinned(d.id, true).unwrap();
    assert_eq!(ids(&store), [d.id, a.id, b.id]);
    assert!(store.project(d.id).unwrap().pinned);
}

#[test]
fn move_project_to_collection_records_event() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c1 = collection(&mut store, "Trabajo");
    let c2 = collection(&mut store, "Casa");
    let p = store.create_project(new_project(&c1, "A", "AA")).unwrap();
    let moved = store.move_project_to_collection(p.id, c2.id).unwrap();
    assert_eq!(moved.collection_id, c2.id);
    let e = &store.history(p.id).unwrap()[0];
    assert_eq!(e.field, "collection_id");
    assert_eq!(e.old, Some(json!(c1.id.to_string())));
    assert_eq!(e.new, Some(json!(c2.id.to_string())));
    let err = store.move_project_to_collection(p.id, strata_core::Id::new());
    assert!(matches!(
        err,
        Err(Error::NotFound {
            kind: "collections",
            ..
        })
    ));
}

#[test]
fn context_fields_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c = collection(&mut store, "Trabajo");
    let p = store.create_project(new_project(&c, "A", "AA")).unwrap();
    let links = vec![Link {
        title: "Repo".into(),
        url: "https://x.dev".into(),
    }];
    let facts = vec![Fact {
        key: "Stack".into(),
        value: "Rust".into(),
    }];
    store
        .update_project(
            p.id,
            ProjectPatch {
                name: Some("Alfa".into()),
                description_md: Some("# Hola".into()),
                links: Some(links.clone()),
                facts: Some(facts.clone()),
                ..Default::default()
            },
        )
        .unwrap();
    drop(store);
    let store = open(&dir);
    let p = store.project(p.id).unwrap();
    assert_eq!(
        (p.name.as_str(), p.description_md.as_str()),
        ("Alfa", "# Hola")
    );
    assert_eq!((p.links, p.facts), (links, facts));
    assert_eq!(p.theme, None);
}
