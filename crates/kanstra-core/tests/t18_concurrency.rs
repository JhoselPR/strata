use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Barrier};

use kanstra_core::{NewCollection, NewProject, NewTask, Origin, Scope, Store, TaskQuery};

fn project(store: &mut Store) -> Scope {
    let c = store
        .create_collection(NewCollection {
            name: "Col".into(),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap();
    let p = store
        .create_project(NewProject {
            collection_id: c.id,
            name: "Proyecto".into(),
            key: "CX".into(),
            symbol: "rocket".into(),
        })
        .unwrap();
    Scope::Project(p.id)
}

fn add(store: &mut Store, scope: Scope, title: &str) {
    store
        .create_task(NewTask {
            scope,
            title: title.into(),
            ..Default::default()
        })
        .unwrap();
}

#[test]
fn data_version_changes_on_other_connection_commit() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = Store::open(dir.path(), Origin::User).unwrap();
    let mut mcp = Store::open(dir.path(), Origin::Mcp).unwrap();
    let scope = project(&mut user);

    let v0 = user.data_version().unwrap();
    assert_eq!(user.data_version().unwrap(), v0, "stable without commits");

    add(&mut user, scope, "propia");
    assert_eq!(
        user.data_version().unwrap(),
        v0,
        "own writes do not change it"
    );

    add(&mut mcp, scope, "externa");
    let v1 = user.data_version().unwrap();
    assert_ne!(v1, v0, "other connection's commit changes it");
    assert_eq!(user.data_version().unwrap(), v1);
}

#[test]
fn user_undo_after_interleaved_mcp_writes_only_undoes_users_task() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = Store::open(dir.path(), Origin::User).unwrap();
    let mut mcp = Store::open(dir.path(), Origin::Mcp).unwrap();
    let scope = project(&mut user);

    add(&mut user, scope, "u1");
    add(&mut mcp, scope, "m1");
    add(&mut user, scope, "u2");
    add(&mut mcp, scope, "m2");

    assert!(user.undo().unwrap().is_some());
    let mut titles: Vec<String> = user
        .list_tasks(&TaskQuery {
            scope: Some(scope),
            ..Default::default()
        })
        .unwrap()
        .into_iter()
        .map(|t| t.title)
        .collect();
    titles.sort();
    assert_eq!(titles, ["m1", "m2", "u1"]);
}

fn run_writer(dir: &Path, origin: Origin, scope: Scope, tag: &str, start: &Barrier) -> usize {
    let mut store = Store::open(dir, origin).unwrap();
    // Both stores are open: start writing together, so the writes really interleave.
    start.wait();
    let mut errors = 0;
    for i in 0..200 {
        let r = store.create_task(NewTask {
            scope,
            title: format!("{tag}-{i}"),
            ..Default::default()
        });
        if let Err(e) = r {
            eprintln!("{tag} #{i}: {e}");
            errors += 1;
        }
    }
    errors
}

#[test]
fn concurrent_writers_do_not_fail() {
    let dir = tempfile::tempdir().unwrap();
    let scope = {
        let mut s = Store::open(dir.path(), Origin::User).unwrap();
        project(&mut s)
    };
    let groups_before = count(&dir, "SELECT COUNT(*) FROM undo_groups");
    let start = Arc::new(Barrier::new(2));
    let (d1, d2) = (dir.path().to_path_buf(), dir.path().to_path_buf());
    let (s1, s2) = (start.clone(), start);
    let a = std::thread::spawn(move || run_writer(&d1, Origin::User, scope, "u", &s1));
    let b = std::thread::spawn(move || run_writer(&d2, Origin::Mcp, scope, "m", &s2));
    assert_eq!(a.join().unwrap(), 0, "user writer errors");
    assert_eq!(b.join().unwrap(), 0, "mcp writer errors");

    assert_eq!(count(&dir, "SELECT COUNT(*) FROM tasks"), 400);

    let conn = rusqlite::Connection::open(dir.path().join("kanstra.db")).unwrap();
    let pairs: Vec<(String, i64)> = conn
        .prepare("SELECT scope, number FROM tasks")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        pairs.iter().collect::<HashSet<_>>().len(),
        400,
        "unique (scope, number)"
    );
    let mut numbers: Vec<i64> = pairs.iter().map(|(_, n)| *n).collect();
    numbers.sort();
    assert_eq!(
        numbers,
        (1..=400).collect::<Vec<i64>>(),
        "no gaps, no reuse"
    );

    // One undo group per write, each with its own seq.
    let groups = count(&dir, "SELECT COUNT(*) FROM undo_groups") - groups_before;
    assert_eq!(groups, 400, "one undo group per create");
    assert_eq!(
        count(
            &dir,
            "SELECT COUNT(*) FROM undo_groups WHERE label = 'Crear tarea'"
        ),
        400
    );
    assert_eq!(
        count(
            &dir,
            "SELECT COUNT(*) FROM undo_groups WHERE origin = 'user' AND label = 'Crear tarea'"
        ),
        200
    );
    assert_eq!(
        count(&dir, "SELECT COUNT(DISTINCT seq) FROM undo_groups"),
        count(&dir, "SELECT COUNT(*) FROM undo_groups"),
        "unique undo seq"
    );
}

fn count(dir: &tempfile::TempDir, sql: &str) -> i64 {
    rusqlite::Connection::open(dir.path().join("kanstra.db"))
        .unwrap()
        .query_row(sql, [], |r| r.get(0))
        .unwrap()
}
