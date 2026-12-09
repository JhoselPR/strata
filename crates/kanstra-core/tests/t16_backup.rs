use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Datelike, Duration, NaiveDate};
use kanstra_core::{Error, NewCollection, Origin, Store};

fn open(dir: &Path) -> Store {
    Store::open(dir, Origin::User).unwrap()
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn name(date: NaiveDate) -> String {
    format!("kanstra-{}", date.format("%Y-%m-%d"))
}

fn add_collection(store: &mut Store, n: &str) {
    store
        .create_collection(NewCollection {
            name: n.into(),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap();
}

fn names(store: &Store) -> Vec<String> {
    store
        .list_collections()
        .unwrap()
        .into_iter()
        .map(|c| c.name)
        .collect()
}

#[test]
fn backup_once_per_day() {
    let data = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let mut store = open(data.path());
    let first = store
        .run_backup_if_due(dest.path(), d(2030, 1, 5))
        .unwrap()
        .unwrap();
    assert_eq!(first, dest.path().join("kanstra-2030-01-05"));
    assert!(first.join("kanstra.db").is_file());
    assert!(first.join("attachments").is_dir());
    assert_eq!(
        store.run_backup_if_due(dest.path(), d(2030, 1, 5)).unwrap(),
        None
    );
    assert!(store
        .run_backup_if_due(dest.path(), d(2030, 1, 6))
        .unwrap()
        .is_some());
}

#[test]
fn backup_db_opens_with_same_data() {
    let data = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let mut store = open(data.path());
    add_collection(&mut store, "Uno");
    fs::write(data.path().join("attachments/a.txt"), "hola").unwrap();
    let b = store
        .run_backup_if_due(dest.path(), d(2030, 1, 5))
        .unwrap()
        .unwrap();
    assert_eq!(
        fs::read_to_string(b.join("attachments/a.txt")).unwrap(),
        "hola"
    );
    let copy = tempfile::tempdir().unwrap();
    fs::copy(b.join("kanstra.db"), copy.path().join("kanstra.db")).unwrap();
    let s2 = open(copy.path());
    assert_eq!(names(&s2), names(&store));
}

#[test]
fn backup_dest_with_quote_works() {
    let data = tempfile::tempdir().unwrap();
    let base = tempfile::tempdir().unwrap();
    let dest = base.path().join("it's \"a\" dest");
    let mut store = open(data.path());
    let b = store
        .run_backup_if_due(&dest, d(2030, 1, 5))
        .unwrap()
        .unwrap();
    assert!(b.join("kanstra.db").is_file());
}

#[test]
fn stale_partial_dir_does_not_block() {
    let data = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let partial = dest.path().join(".kanstra-2030-01-05.partial");
    fs::create_dir_all(partial.join("attachments")).unwrap();
    fs::write(partial.join("kanstra.db"), "garbage").unwrap();
    let mut store = open(data.path());
    let b = store
        .run_backup_if_due(dest.path(), d(2030, 1, 5))
        .unwrap()
        .unwrap();
    assert!(b.join("kanstra.db").is_file());
    assert!(!partial.exists());
}

#[test]
fn prune_keeps_30_recent_plus_12_weekly() {
    let dest = tempfile::tempdir().unwrap();
    let today = d(2030, 7, 20);
    let mut all = vec![];
    for i in 0..200 {
        let date = today - Duration::days(i);
        fs::create_dir(dest.path().join(name(date))).unwrap();
        all.push(date);
    }
    // Unrelated entries must survive.
    for other in [
        "notas",
        "kanstra-2030-13-45",
        "kanstra-2030-1-5",
        "kanstra-2030-01-05.bak",
        "pre-restore-1",
    ] {
        fs::create_dir(dest.path().join(other)).unwrap();
    }
    fs::write(dest.path().join("kanstra-2020-01-01"), "file").unwrap();

    let mut expected: std::collections::BTreeSet<NaiveDate> =
        all.iter().take(30).copied().collect();
    let mut weeks: Vec<((i32, u32), NaiveDate)> = vec![];
    for date in &all {
        let w = date.iso_week();
        let key = (w.year(), w.week());
        if !weeks.iter().any(|(k, _)| *k == key) {
            weeks.push((key, *date));
        }
    }
    for (_, date) in weeks.iter().take(12) {
        expected.insert(*date);
    }

    let removed = kanstra_core::prune_backups(dest.path(), today).unwrap();
    let mut remaining: std::collections::BTreeSet<NaiveDate> = Default::default();
    for e in fs::read_dir(dest.path()).unwrap() {
        let n = e.unwrap().file_name().into_string().unwrap();
        if let Some(rest) = n.strip_prefix("kanstra-") {
            if let Ok(date) = NaiveDate::parse_from_str(rest, "%Y-%m-%d") {
                if rest.len() == 10 && dest.path().join(&n).is_dir() {
                    remaining.insert(date);
                }
            }
        }
    }
    assert_eq!(remaining, expected);
    assert_eq!(removed.len(), 200 - expected.len());
    for other in [
        "notas",
        "kanstra-2030-13-45",
        "kanstra-2030-1-5",
        "kanstra-2030-01-05.bak",
        "pre-restore-1",
        "kanstra-2020-01-01",
    ] {
        assert!(dest.path().join(other).exists(), "{other} touched");
    }
}

fn backup_of(store: &mut Store, dest: &Path, date: NaiveDate) -> PathBuf {
    store.run_backup_if_due(dest, date).unwrap().unwrap()
}

#[test]
fn restore_replaces_data_and_keeps_previous() {
    let data = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let mut store = open(data.path());
    add_collection(&mut store, "Antes");
    fs::write(data.path().join("attachments/old.txt"), "old").unwrap();
    let b = backup_of(&mut store, dest.path(), d(2030, 1, 5));
    add_collection(&mut store, "Despues");
    fs::write(data.path().join("attachments/new.txt"), "new").unwrap();
    // an earlier pre-restore dir must never be moved
    let earlier = data.path().join("pre-restore-earlier");
    fs::create_dir(&earlier).unwrap();
    drop(store);

    Store::restore_backup(&b, data.path()).unwrap();

    let restored = open(data.path());
    assert_eq!(names(&restored), vec!["Antes".to_string()]);
    assert!(data.path().join("attachments/old.txt").is_file());
    assert!(!data.path().join("attachments/new.txt").exists());
    assert!(earlier.is_dir());

    let kept: Vec<PathBuf> = fs::read_dir(data.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("pre-restore-")
                && *p != earlier
        })
        .collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        fs::read_to_string(kept[0].join("attachments/new.txt")).unwrap(),
        "new"
    );
    let prev_copy = tempfile::tempdir().unwrap();
    fs::copy(
        kept[0].join("kanstra.db"),
        prev_copy.path().join("kanstra.db"),
    )
    .unwrap();
    let prev = open(prev_copy.path());
    assert_eq!(
        names(&prev),
        vec!["Antes".to_string(), "Despues".to_string()]
    );
}

#[test]
fn restore_rejects_newer_schema() {
    let data = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let mut store = open(data.path());
    add_collection(&mut store, "Actual");
    let b = backup_of(&mut store, dest.path(), d(2030, 1, 5));
    let current = store.schema_version().unwrap();
    drop(store);
    let conn = rusqlite::Connection::open(b.join("kanstra.db")).unwrap();
    conn.pragma_update(None, "user_version", current + 1)
        .unwrap();
    drop(conn);

    match Store::restore_backup(&b, data.path()) {
        Err(Error::UnsupportedFormat(v)) => assert_eq!(v, current + 1),
        other => panic!("unexpected: {other:?}"),
    }
    assert_eq!(names(&open(data.path())), vec!["Actual".to_string()]);
    let pre = fs::read_dir(data.path()).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_str()
            .unwrap()
            .starts_with("pre-restore-")
    });
    assert!(!pre);
}

#[test]
fn restore_rejects_corrupt_backup_untouched() {
    let data = tempfile::tempdir().unwrap();
    let bad = tempfile::tempdir().unwrap();
    let mut store = open(data.path());
    add_collection(&mut store, "Actual");
    drop(store);
    fs::write(bad.path().join("kanstra.db"), vec![7u8; 8192]).unwrap();
    assert!(Store::restore_backup(bad.path(), data.path()).is_err());
    assert_eq!(names(&open(data.path())), vec!["Actual".to_string()]);
}

#[test]
fn backup_dir_setting_roundtrips() {
    let data = tempfile::tempdir().unwrap();
    let mut store = open(data.path());
    assert_eq!(store.backup_dir().unwrap(), None);
    store.set_backup_dir(Some("/tmp/x".into())).unwrap();
    assert_eq!(store.backup_dir().unwrap().as_deref(), Some("/tmp/x"));
    store.set_backup_dir(None).unwrap();
    assert_eq!(store.backup_dir().unwrap(), None);
}

fn read_all(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = vec![];
    fn walk(base: &Path, p: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for e in fs::read_dir(p).unwrap() {
            let e = e.unwrap().path();
            if e.is_dir() {
                walk(base, &e, out);
            } else {
                let rel = e.strip_prefix(base).unwrap().to_string_lossy().to_string();
                out.push((rel, fs::read(&e).unwrap()));
            }
        }
    }
    walk(dir, dir, &mut out);
    out.sort();
    out
}

#[test]
fn failed_restore_never_loses_original_bytes() {
    for step in 0..6 {
        let data = tempfile::tempdir().unwrap();
        let dest = tempfile::tempdir().unwrap();
        let mut store = open(data.path());
        add_collection(&mut store, "Actual");
        fs::write(data.path().join("attachments/keep.txt"), "keep").unwrap();
        let b = backup_of(&mut store, dest.path(), d(2030, 1, 5));
        fs::write(b.join("attachments/from_backup.txt"), "b").unwrap();
        drop(store);
        let before = read_all(data.path());

        kanstra_core::fail_restore_at_step_for_tests(Some(step));
        let r = Store::restore_backup(&b, data.path());
        kanstra_core::fail_restore_at_step_for_tests(None);
        if r.is_ok() {
            continue;
        }
        assert_eq!(read_all(data.path()), before, "step {step}");
    }
}

#[test]
fn restore_includes_wal_content() {
    let data = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    // Source dir with committed data living only in the WAL.
    let mut store = open(src.path());
    add_collection(&mut store, "EnWal");
    let leak = std::mem::ManuallyDrop::new(store);
    let wal = src.path().join("kanstra.db-wal");
    assert!(fs::metadata(&wal).unwrap().len() > 0);
    let snap = tempfile::tempdir().unwrap();
    fs::copy(
        src.path().join("kanstra.db"),
        snap.path().join("kanstra.db"),
    )
    .unwrap();
    fs::copy(&wal, snap.path().join("kanstra.db-wal")).unwrap();
    drop(std::mem::ManuallyDrop::into_inner(leak));

    drop(open(data.path()));
    Store::restore_backup(snap.path(), data.path()).unwrap();
    assert!(names(&open(data.path())).contains(&"EnWal".to_string()));
}

#[test]
fn unrelated_partial_dirs_survive() {
    let data = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    fs::create_dir(dest.path().join(".photos.partial")).unwrap();
    fs::create_dir(dest.path().join(".kanstra-2030-13-45.partial")).unwrap();
    let mut store = open(data.path());
    store.run_backup_if_due(dest.path(), d(2030, 1, 5)).unwrap();
    assert!(dest.path().join(".photos.partial").is_dir());
    assert!(dest.path().join(".kanstra-2030-13-45.partial").is_dir());
}

#[test]
fn restore_refuses_while_a_store_is_open() {
    let data = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let mut store = open(data.path());
    add_collection(&mut store, "Antes");
    let b = backup_of(&mut store, dest.path(), d(2030, 1, 5));
    add_collection(&mut store, "Despues");
    // Any open store blocks the restore, in this process or another one.
    let mcp = Store::open(data.path(), Origin::Mcp).unwrap();
    drop(store);
    let before = read_all(data.path());

    assert!(matches!(
        Store::restore_backup(&b, data.path()),
        Err(Error::InUse)
    ));
    assert_eq!(read_all(data.path()), before, "nothing touched");
    assert_eq!(
        names(&mcp),
        vec!["Antes".to_string(), "Despues".to_string()]
    );

    drop(mcp);
    Store::restore_backup(&b, data.path()).unwrap();
    assert_eq!(names(&open(data.path())), vec!["Antes".to_string()]);
}
