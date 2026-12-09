use kanstra_core::{
    NewCollection, NewProject, NewTask, Origin, Scope, SearchKind, Store, TaskPatch,
};

fn open(dir: &tempfile::TempDir) -> Store {
    Store::open(dir.path(), Origin::User).unwrap()
}

fn task(store: &mut Store, title: &str) -> kanstra_core::Task {
    store
        .create_task(NewTask {
            title: title.into(),
            ..Default::default()
        })
        .unwrap()
}

fn project(store: &mut Store, name: &str, key: &str) -> kanstra_core::Project {
    let c = store
        .create_collection(NewCollection {
            name: format!("Colección {key}"),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap();
    store
        .create_project(NewProject {
            collection_id: c.id,
            name: name.into(),
            key: key.into(),
            symbol: "rocket".into(),
        })
        .unwrap()
}

#[test]
fn partial_word_matches() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let t = task(&mut s, "Revisar webhook");
    let hits = s.search("webh", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].kind, SearchKind::Task);
    assert_eq!(hits[0].id, t.id);
    assert_eq!(hits[0].title, "Revisar webhook");
    assert!(!hits[0].archived);
    assert!(hits[0].snippet.contains("webhook"));
}

#[test]
fn search_ignores_accents_and_case() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let t = task(&mut s, "Revisión del cliente");
    assert_eq!(s.search("revision", 10).unwrap()[0].id, t.id);
    assert_eq!(s.search("REVISIÓN", 10).unwrap()[0].id, t.id);
    assert_eq!(s.search("revisión cli", 10).unwrap().len(), 1);
}

#[test]
fn fts_syntax_chars_do_not_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    task(&mut s, "foo bar");
    for q in [
        "\"foo* (bar",
        "AND",
        "NOT OR",
        "a:b",
        "-",
        "\"",
        "^x",
        "(",
        "foo\"\"bar",
        "NEAR(a b)",
    ] {
        assert!(s.search(q, 10).is_ok(), "query {q:?}");
    }
    assert_eq!(s.search("foo bar", 10).unwrap().len(), 1);
    assert!(s.search("", 10).unwrap().is_empty());
    assert!(s.search("   \t ", 10).unwrap().is_empty());
}

#[test]
fn update_reindexes_and_delete_removes() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let t = task(&mut s, "Alpha");
    s.update_task(
        t.id,
        TaskPatch {
            title: Some("Beta".into()),
            description_md: Some("detalle gamma".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(s.search("alpha", 10).unwrap().is_empty());
    assert_eq!(s.search("beta", 10).unwrap().len(), 1);
    assert_eq!(s.search("gamma", 10).unwrap().len(), 1);
    s.archive_task(t.id, true).unwrap();
    s.delete_task_permanently(t.id).unwrap();
    assert!(s.search("beta", 10).unwrap().is_empty());
    assert!(s.search("gamma", 10).unwrap().is_empty());
}

#[test]
fn finds_projects_and_collections() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let p = project(&mut s, "Lanzamiento web", "LAN");
    let hits = s.search("lanzam", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].kind, hits[0].id), (SearchKind::Project, p.id));
    let hits = s.search("colección", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].kind, SearchKind::Collection);
    assert_eq!(hits[0].id, p.collection_id);
}

#[test]
fn archived_hits_come_last_and_are_flagged() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let old = task(&mut s, "informe informe informe");
    let new = task(&mut s, "informe");
    s.archive_task(old.id, true).unwrap();
    let hits = s.search("informe", 10).unwrap();
    assert_eq!(
        hits.iter().map(|h| h.id).collect::<Vec<_>>(),
        [new.id, old.id]
    );
    assert_eq!(
        hits.iter().map(|h| h.archived).collect::<Vec<_>>(),
        [false, true]
    );
    s.restore_task(old.id).unwrap();
    assert!(s.search("informe", 10).unwrap().iter().all(|h| !h.archived));
}

#[test]
fn tasks_of_archived_project_are_archived_and_move_keeps_index() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let p = project(&mut s, "Proyecto", "PRY");
    let t = s
        .create_task(NewTask {
            scope: Scope::Project(p.id),
            title: "tarea viajera".into(),
            ..Default::default()
        })
        .unwrap();
    s.archive_project(p.id).unwrap();
    assert!(s.search("viajera", 10).unwrap()[0].archived);
    s.restore_project(p.id).unwrap();
    s.move_task_to_scope(t.id, Scope::General, None).unwrap();
    let hits = s.search("viajera", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert!(!hits[0].archived);
}

#[test]
fn undo_and_redo_reindex() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let t = task(&mut s, "Original");
    s.update_task(
        t.id,
        TaskPatch {
            title: Some("Cambiado".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.search("cambiado", 10).unwrap().len(), 1);
    s.undo().unwrap();
    assert!(s.search("cambiado", 10).unwrap().is_empty());
    assert_eq!(s.search("original", 10).unwrap().len(), 1);
    s.redo().unwrap();
    assert_eq!(s.search("cambiado", 10).unwrap().len(), 1);
    assert!(s.search("original", 10).unwrap().is_empty());
    // undoing the creation removes it from the index
    s.undo().unwrap();
    s.undo().unwrap();
    assert!(s.search("original", 10).unwrap().is_empty());
}

#[test]
fn existing_database_is_backfilled_on_reopen() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut s = open(&dir);
        let p = project(&mut s, "Backfill proyecto", "BKF");
        task(&mut s, "Tarea antigua");
        let _ = p;
    }
    // simulate a database created before the search migration
    rusqlite::Connection::open(dir.path().join("kanstra.db"))
        .unwrap()
        .execute_batch(
            "DROP TABLE search_index; DROP TABLE notes;
             DROP INDEX undo_groups_undo_target; DROP INDEX undo_groups_redoable;
             PRAGMA user_version = 6;",
        )
        .unwrap();
    let s = open(&dir);
    assert_eq!(s.search("antigua", 10).unwrap().len(), 1);
    assert_eq!(s.search("backfill", 10).unwrap().len(), 1);
    assert_eq!(s.search("colección", 10).unwrap().len(), 1);
}

#[test]
fn notes_of_archived_project_are_archived() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let p = project(&mut s, "Viaje", "VJ");
    s.create_note(Scope::Project(p.id), "Pasaporte").unwrap();
    s.create_note(Scope::General, "Pasaporte viejo").unwrap();
    s.archive_project(p.id).unwrap();
    let hits = s.search("pasaporte", 10).unwrap();
    assert_eq!(
        hits.iter()
            .map(|h| (h.title.as_str(), h.archived))
            .collect::<Vec<_>>(),
        vec![("Pasaporte viejo", false), ("Pasaporte", true)]
    );
}
