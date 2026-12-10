use strata_core::text::normalize;
use strata_core::{Collection, CollectionPatch, Error, Id, NewCollection, Origin, Store};
use serde_json::json;

fn open(dir: &tempfile::TempDir) -> Store {
    // These tests name phases in Spanish.
    Store::open_with_locale(dir.path(), Origin::User, Some(strata_core::Locale::Es)).unwrap()
}

fn new_collection(name: &str) -> NewCollection {
    NewCollection {
        name: name.into(),
        symbol: "folder".into(),
        color: "#3B82F6".into(),
    }
}

/// Counts rows of a table through an independent connection.
fn count(dir: &tempfile::TempDir, table: &str) -> i64 {
    let conn = rusqlite::Connection::open(dir.path().join("strata.db")).unwrap();
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

#[test]
fn create_collection_records_created_event() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c = store.create_collection(new_collection("Trabajo")).unwrap();

    let history = store.history(c.id).unwrap();
    assert_eq!(history.len(), 1);
    let e = &history[0];
    assert_eq!(e.field, "*");
    assert_eq!(e.old, None);
    assert_eq!(e.origin, Origin::User);
    assert_eq!(e.table, "collections");
    assert_eq!(e.entity_id, c.id);
    assert_eq!(e.new.as_ref().unwrap()["name"], json!("Trabajo"));

    // One undo group, with its metadata, owns the event.
    let conn = rusqlite::Connection::open(dir.path().join("strata.db")).unwrap();
    let (group_id, seq, origin, undone, undo_of): (String, i64, String, i64, Option<String>) = conn
        .query_row(
            "SELECT group_id, seq, origin, undone, undo_of FROM undo_groups",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap();
    assert_eq!(group_id, e.group_id.to_string());
    assert_eq!(
        (seq, origin.as_str(), undone, undo_of),
        (1, "user", 0, None)
    );
}

#[test]
fn update_records_old_and_new() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c = store.create_collection(new_collection("Trabajo")).unwrap();
    let updated = store
        .update_collection(
            c.id,
            CollectionPatch {
                name: Some("Work".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(updated.name, "Work");

    let history = store.history(c.id).unwrap();
    assert_eq!(history.len(), 2);
    let e = &history[0]; // most recent first
    assert_eq!(e.field, "name");
    assert_eq!(e.old, Some(json!("Trabajo")));
    assert_eq!(e.new, Some(json!("Work")));
    assert_ne!(e.group_id, history[1].group_id);
    assert_eq!(history[1].field, "*");
}

#[test]
fn noop_update_records_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c = store.create_collection(new_collection("Trabajo")).unwrap();
    store
        .update_collection(
            c.id,
            CollectionPatch {
                name: Some("Trabajo".into()),
                color: Some("#3B82F6".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(store.history(c.id).unwrap().len(), 1);
    assert_eq!(count(&dir, "events"), 1);
    assert_eq!(count(&dir, "undo_groups"), 1);
}

#[test]
fn mcp_origin_is_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path(), Origin::Mcp).unwrap();
    let c = store.create_collection(new_collection("Trabajo")).unwrap();
    let history = store.history(c.id).unwrap();
    assert_eq!(history[0].origin, Origin::Mcp);
}

#[test]
fn rejects_empty_name_and_bad_color() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    assert!(matches!(
        store.create_collection(new_collection("  ")),
        Err(Error::Validation(_))
    ));
    let mut bad = new_collection("Trabajo");
    bad.color = "red".into();
    assert!(matches!(
        store.create_collection(bad),
        Err(Error::Validation(_))
    ));
    let c = store.create_collection(new_collection("Trabajo")).unwrap();
    for patch in [
        CollectionPatch {
            name: Some(" ".into()),
            ..Default::default()
        },
        CollectionPatch {
            color: Some("#12345G".into()),
            ..Default::default()
        },
    ] {
        assert!(matches!(
            store.update_collection(c.id, patch),
            Err(Error::Validation(_))
        ));
    }
    assert!(matches!(
        store.update_collection(Id::new(), CollectionPatch::default()),
        Err(Error::NotFound { .. })
    ));
    assert_eq!(store.list_collections().unwrap().len(), 1);
}

#[test]
fn failed_write_is_atomic() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c = Collection {
        id: Id::new(),
        name: "Trabajo".into(),
        symbol: "folder".into(),
        color: "#3B82F6".into(),
        sort: 1.0,
        created_at: chrono::Utc::now(),
    };
    let result: strata_core::Result<()> = store.write("create", |tx| {
        tx.insert(&c)?;
        Err(Error::Validation(strata_core::Invalid { code: "internal", args: vec!["boom".into()] }))
    });
    assert!(matches!(result, Err(Error::Validation(_))));
    assert!(store.list_collections().unwrap().is_empty());
    assert!(store.history(c.id).unwrap().is_empty());
    assert_eq!(count(&dir, "events"), 0);
    assert_eq!(count(&dir, "undo_groups"), 0);
}

#[test]
fn normalize_strips_accents_and_case() {
    assert_eq!(normalize(" Revisión "), "revision");
    assert_eq!(normalize("DISEÑO"), "diseno");
    assert_eq!(normalize("İstanbul"), normalize("istanbul"));
}

#[test]
fn list_is_sorted_and_reorder_moves() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = store.create_collection(new_collection("A")).unwrap();
    let b = store.create_collection(new_collection("B")).unwrap();
    let c = store.create_collection(new_collection("C")).unwrap();
    assert_eq!((a.sort, b.sort, c.sort), (1.0, 2.0, 3.0));

    let names = |store: &Store| -> Vec<String> {
        store
            .list_collections()
            .unwrap()
            .into_iter()
            .map(|c| c.name)
            .collect()
    };
    store.reorder_collection(c.id, 0).unwrap();
    assert_eq!(names(&store), ["C", "A", "B"]);
    store.reorder_collection(c.id, 1).unwrap(); // between A and B: midpoint
    assert_eq!(names(&store), ["A", "C", "B"]);
    assert_eq!(store.list_collections().unwrap()[1].sort, 1.5);
    store.reorder_collection(a.id, 2).unwrap(); // to the end: max + 1
    assert_eq!(names(&store), ["C", "B", "A"]);
    assert_eq!(store.list_collections().unwrap()[2].sort, 3.0);

    let history = store.history(a.id).unwrap();
    assert_eq!(history[0].field, "sort");
    assert_eq!(history[0].old, Some(json!(1.0)));
    assert_eq!(history[0].new, Some(json!(3.0)));
}

#[test]
fn collections_survive_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let c = open(&dir)
        .create_collection(new_collection("Trabajo"))
        .unwrap();
    let store = open(&dir);
    assert_eq!(store.list_collections().unwrap(), vec![c.clone()]);
    assert_eq!(store.history(c.id).unwrap().len(), 1);
}

fn fixed_collection() -> Collection {
    Collection {
        id: Id::new(),
        name: "Trabajo".into(),
        symbol: "folder".into(),
        color: "#3B82F6".into(),
        sort: 1.0,
        created_at: "2026-12-09T10:00:00.123456Z".parse().unwrap(),
    }
}

#[test]
fn delete_records_full_row_as_old() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c = fixed_collection();
    store.write("create", |tx| tx.insert(&c)).unwrap();
    store
        .write("delete", |tx| tx.delete::<Collection>(c.id))
        .unwrap();

    assert!(store.list_collections().unwrap().is_empty());
    let history = store.history(c.id).unwrap();
    assert_eq!(history.len(), 2);
    let e = &history[0];
    assert_eq!((e.table.as_str(), e.field.as_str()), ("collections", "*"));
    assert_eq!(e.old, Some(serde_json::to_value(&c).unwrap()));
    assert_eq!(e.new, None);
    assert!(matches!(
        store.write("delete", |tx| tx.delete::<Collection>(c.id)),
        Err(Error::NotFound { .. })
    ));
}

#[test]
fn record_stores_non_row_events_as_given() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let task_id = Id::new();
    store
        .write("override", |tx| {
            tx.record(
                "tasks",
                task_id,
                "rule_override",
                json!(null),
                json!({"phase": "Hecho"}),
            )
        })
        .unwrap();
    let history = store.history(task_id).unwrap();
    assert_eq!(history.len(), 1);
    let e = &history[0];
    assert_eq!(e.table, "tasks");
    assert_eq!(e.entity_id, task_id);
    assert_eq!(e.field, "rule_override");
    assert_eq!(e.old, Some(json!(null)));
    assert_eq!(e.new, Some(json!({"phase": "Hecho"})));
}

#[test]
fn update_rejects_values_of_the_wrong_type() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let c = store.create_collection(new_collection("Trabajo")).unwrap();
    for (field, value) in [
        ("sort", json!("abc")),
        ("sort", json!(true)),
        ("name", json!(5)),
        ("name", json!(true)),
        ("name", json!(null)),
        ("created_at", json!("yesterday")),
        ("id", json!("nope")),
        ("missing", json!("x")),
    ] {
        let result = store.write("x", |tx| {
            tx.update::<Collection>(c.id, field, value.clone())
        });
        assert!(
            matches!(result, Err(Error::Validation(_))),
            "{field} = {value}: {result:?}"
        );
    }
    // The table stays readable and nothing was recorded.
    assert_eq!(store.list_collections().unwrap(), vec![c.clone()]);
    assert_eq!(store.history(c.id).unwrap().len(), 1);

    // A valid value of another JSON representation is recorded as read back.
    store
        .write("x", |tx| tx.update::<Collection>(c.id, "sort", json!(2)))
        .unwrap();
    let e = &store.history(c.id).unwrap()[0];
    assert_eq!(e.new, Some(json!(2.0)));
    assert_eq!(json!(store.list_collections().unwrap()[0].sort), json!(2.0));
}

#[test]
fn timestamps_are_stored_fixed_width() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    store.create_collection(new_collection("Trabajo")).unwrap();
    let conn = rusqlite::Connection::open(dir.path().join("strata.db")).unwrap();
    let (created_at, event_at, group_at): (String, String, String) = conn
        .query_row(
            "SELECT c.created_at, e.at, g.at FROM collections c, events e, undo_groups g",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    for t in [created_at, event_at, group_at] {
        // 2026-12-09T10:00:00.123456Z
        assert_eq!(t.len(), 27, "{t}");
        assert!(t.ends_with('Z') && t.as_bytes()[19] == b'.', "{t}");
    }
}
