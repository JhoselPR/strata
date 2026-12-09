use std::collections::HashSet;
use std::path::Path;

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

fn run_writer(dir: &Path, origin: Origin, scope: Scope, tag: &str) -> usize {
    let mut store = Store::open(dir, origin).unwrap();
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
    let (d1, d2) = (dir.path().to_path_buf(), dir.path().to_path_buf());
    let a = std::thread::spawn(move || run_writer(&d1, Origin::User, scope, "u"));
    let b = std::thread::spawn(move || run_writer(&d2, Origin::Mcp, scope, "m"));
    assert_eq!(a.join().unwrap(), 0, "user writer errors");
    assert_eq!(b.join().unwrap(), 0, "mcp writer errors");

    let conn = rusqlite::Connection::open(dir.path().join("kanstra.db")).unwrap();
    let total: i64 = conn
        .query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0))
        .unwrap();
    assert_eq!(total, 400);

    let numbers: Vec<i64> = conn
        .prepare("SELECT number FROM tasks")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        numbers.iter().collect::<HashSet<_>>().len(),
        400,
        "unique numbers"
    );

    let seqs: i64 = conn
        .query_row("SELECT COUNT(DISTINCT seq) FROM undo_groups", [], |r| {
            r.get(0)
        })
        .unwrap();
    let groups: i64 = conn
        .query_row("SELECT COUNT(*) FROM undo_groups", [], |r| r.get(0))
        .unwrap();
    assert_eq!(seqs, groups, "unique undo seq");
}
