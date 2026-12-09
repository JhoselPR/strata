use kanstra_core::{Id, Origin, Store};
use std::str::FromStr;

fn open(dir: &tempfile::TempDir) -> Store {
    Store::open(dir.path(), Origin::User).unwrap()
}

#[test]
fn open_creates_db_in_wal_mode() {
    let dir = tempfile::tempdir().unwrap();
    let _store = open(&dir);
    assert!(dir.path().join("kanstra.db").exists());
    assert!(dir.path().join("attachments").is_dir());
    let conn = rusqlite::Connection::open(dir.path().join("kanstra.db")).unwrap();
    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode.to_lowercase(), "wal");
}

#[test]
fn reopen_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let v1 = open(&dir).schema_version().unwrap();
    let v2 = open(&dir).schema_version().unwrap();
    assert!(v1 >= 1);
    assert_eq!(v1, v2);
}

#[test]
fn ids_are_time_ordered() {
    let ids: Vec<Id> = (0..1000).map(|_| Id::new()).collect();
    assert!(ids.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn id_roundtrips_through_string() {
    let id = Id::new();
    let s = id.to_string();
    assert_eq!(s.len(), 36);
    assert_eq!(Id::from_str(&s).unwrap(), id);
    let json = serde_json::to_string(&id).unwrap();
    assert_eq!(json, format!("\"{s}\""));
    assert_eq!(serde_json::from_str::<Id>(&json).unwrap(), id);
    assert!(Id::from_str("nope").is_err());
}

#[test]
fn settings_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    assert_eq!(store.get_setting::<u8>("x").unwrap(), None);
    store.set_setting("x", &5u8).unwrap();
    assert_eq!(store.get_setting::<u8>("x").unwrap(), Some(5));
    store.set_setting("x", &7u8).unwrap();
    assert_eq!(store.get_setting::<u8>("x").unwrap(), Some(7));
}

#[test]
fn ui_state_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    assert_eq!(store.get_ui_state("k").unwrap(), None);
    store.set_ui_state("k", r#"{"a":1}"#).unwrap();
    assert_eq!(
        store.get_ui_state("k").unwrap().as_deref(),
        Some(r#"{"a":1}"#)
    );
    assert_eq!(store.data_dir(), dir.path());
}

#[test]
fn open_sets_connection_pragmas() {
    let dir = tempfile::tempdir().unwrap();
    let store = open(&dir);
    assert_eq!(store.pragma_i64("foreign_keys"), 1);
    assert_eq!(store.pragma_i64("busy_timeout"), 5000);
    assert_eq!(store.pragma_i64("synchronous"), 1);
}

#[test]
fn concurrent_open_on_fresh_dir_migrates_once() {
    for _ in 0..20 {
        let dir = tempfile::tempdir().unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(4));
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let path = dir.path().to_path_buf();
                let b = barrier.clone();
                std::thread::spawn(move || {
                    b.wait();
                    Store::open(&path, Origin::Mcp)
                        .unwrap()
                        .schema_version()
                        .unwrap()
                })
            })
            .collect();
        let versions: Vec<u32> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert!(versions.iter().all(|v| *v == versions[0] && *v >= 1));
    }
}

#[test]
fn newer_database_is_refused_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let current = open(&dir).schema_version().unwrap();
    let db = dir.path().join("kanstra.db");
    rusqlite::Connection::open(&db)
        .unwrap()
        .pragma_update(None, "user_version", current + 1)
        .unwrap();

    match Store::open(dir.path(), Origin::User) {
        Err(kanstra_core::Error::UnsupportedFormat(v)) => assert_eq!(v, current + 1),
        Err(e) => panic!("unexpected error: {e}"),
        Ok(_) => panic!("a newer database must not open"),
    }
    let version: u32 = rusqlite::Connection::open(&db)
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, current + 1, "not migrated or rewritten");
}
