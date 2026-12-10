use strata_core::{
    DependencyKind, Error, Id, NewCollection, NewDependency, NewProject, NewTask, Origin, Priority,
    Scope, Store, Task, TaskPatch,
};

fn open(dir: &tempfile::TempDir) -> Store {
    Store::open(dir.path(), Origin::User).unwrap()
}

fn open_mcp(dir: &tempfile::TempDir) -> Store {
    Store::open(dir.path(), Origin::Mcp).unwrap()
}

fn project(store: &mut Store, key: &str) -> (Id, Scope) {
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
    (p.id, Scope::Project(p.id))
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

fn retitle(store: &mut Store, id: Id, title: &str) -> Task {
    store
        .update_task(
            id,
            TaskPatch {
                title: Some(title.into()),
                ..Default::default()
            },
        )
        .unwrap()
}

/// A task without `updated_at`, which undo and redo leave alone (bookkeeping).
fn content(mut t: Task) -> Task {
    t.updated_at = t.created_at;
    t
}

fn exists(store: &Store, id: Id) -> bool {
    match store.task(id) {
        Ok(_) => true,
        Err(Error::NotFound { .. }) => false,
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn undo_title_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let t = task(&mut store, Scope::General, "Antes");
    retitle(&mut store, t.id, "Después");

    assert_eq!(store.undo().unwrap().as_deref(), Some("task.edit"));
    let back = store.task(t.id).unwrap();
    assert_eq!(content(back), content(t.clone()), "title restored");

    // The undo itself is in the history, by the user.
    let latest = &store.history(t.id).unwrap()[0];
    assert_eq!(latest.origin, Origin::User);
    // Undo does not replay `updated_at` (bookkeeping): the newest event is the title.
    assert_eq!(latest.field, "title");
    assert_eq!(latest.old, Some(serde_json::json!("Después")));
    assert_eq!(latest.new, Some(serde_json::json!("Antes")));
}

#[test]
fn undo_create_removes_task() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (pid, scope) = project(&mut store, "CX");
    let t = task(&mut store, scope, "Nueva");
    assert_eq!(store.project(pid).unwrap().next_number, 2);

    assert_eq!(store.undo().unwrap().as_deref(), Some("task.create"));
    assert!(!exists(&store, t.id));
    // Task numbers are never rewound: CX-1 is not handed out again.
    assert_eq!(store.project(pid).unwrap().next_number, 2);
    let next = task(&mut store, scope, "Otra");
    assert_eq!(next.number, 2);
}

#[test]
fn undo_permanent_delete_restores_task_and_checklist() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (_, scope) = project(&mut store, "CX");
    let t = task(&mut store, scope, "Borrable");
    let other = task(&mut store, scope, "Depende");
    let a = store.add_checklist_item(t.id, "uno").unwrap();
    let b = store.add_checklist_item(t.id, "dos").unwrap();
    store
        .add_dependency(t.id, NewDependency::External { text: "x".into() })
        .unwrap();
    store
        .add_dependency(other.id, NewDependency::Task { task_id: t.id })
        .unwrap();
    let archived = store.archive_task(t.id, true).unwrap();
    store.delete_task_permanently(t.id).unwrap();
    assert!(!exists(&store, t.id));

    assert_eq!(store.undo().unwrap().as_deref(), Some("task.delete"));
    assert_eq!(store.task(t.id).unwrap(), archived);
    assert_eq!(store.checklist(t.id).unwrap(), vec![a, b]);
    assert_eq!(store.dependencies(t.id).unwrap().len(), 1);
    let incoming = store.dependencies(other.id).unwrap();
    assert_eq!(incoming.len(), 1);
    assert_eq!(incoming[0].dep.kind, DependencyKind::Task);
    assert_eq!(incoming[0].dep.target_task_id, Some(t.id));

    // One more undo un-archives it.
    assert_eq!(store.undo().unwrap().as_deref(), Some("task.archive"));
    assert!(store.task(t.id).unwrap().archived_at.is_none());
}

#[test]
fn redo_reapplies_and_new_action_clears_redo() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let t = task(&mut store, Scope::General, "A");
    let b = retitle(&mut store, t.id, "B");
    let c = retitle(&mut store, t.id, "C");

    assert_eq!(store.redo().unwrap(), None, "nothing undone yet");
    store.undo().unwrap();
    store.undo().unwrap();
    assert_eq!(content(store.task(t.id).unwrap()), content(t.clone()));

    assert_eq!(store.redo().unwrap().as_deref(), Some("task.edit"));
    assert_eq!(content(store.task(t.id).unwrap()), content(b.clone()));
    assert_eq!(store.redo().unwrap().as_deref(), Some("task.edit"));
    assert_eq!(content(store.task(t.id).unwrap()), content(c.clone()));
    assert_eq!(store.redo().unwrap(), None);

    // A redone group is undoable again.
    store.undo().unwrap();
    assert_eq!(content(store.task(t.id).unwrap()), content(b.clone()));

    // A fresh action empties the redo stack.
    store.undo().unwrap();
    retitle(&mut store, t.id, "D");
    assert_eq!(store.redo().unwrap(), None);
    assert_eq!(store.task(t.id).unwrap().title, "D");
    // ...and undo goes to the fresh action, then past the undone ones.
    store.undo().unwrap();
    assert_eq!(store.task(t.id).unwrap().title, "A");
    assert_eq!(store.undo().unwrap().as_deref(), Some("task.create"));
    assert!(!exists(&store, t.id));
    assert_eq!(store.undo().unwrap(), None);
}

#[test]
fn undo_survives_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let t = {
        let mut store = open(&dir);
        let t = task(&mut store, Scope::General, "A");
        retitle(&mut store, t.id, "B");
        retitle(&mut store, t.id, "C");
        t
    };
    {
        let mut store = open(&dir);
        store.undo().unwrap();
        assert_eq!(store.task(t.id).unwrap().title, "B");
    }
    {
        let mut store = open(&dir);
        store.undo().unwrap();
        assert_eq!(store.task(t.id).unwrap().title, "A");
    }
    {
        let mut store = open(&dir);
        store.redo().unwrap();
        assert_eq!(store.task(t.id).unwrap().title, "B");
        retitle(&mut store, t.id, "X");
    }
    // The fresh action's invalidation of redo is persisted too.
    let mut store = open(&dir);
    assert_eq!(store.redo().unwrap(), None);
    store.undo().unwrap();
    assert_eq!(store.task(t.id).unwrap().title, "B");
}

#[test]
fn undo_conflicts_when_other_origin_changed_field() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    let mut mcp = open_mcp(&dir);
    let t = task(&mut user, Scope::General, "A");
    retitle(&mut user, t.id, "B");
    let by_claude = retitle(&mut mcp, t.id, "Claude");
    let events = user.history(t.id).unwrap().len();

    assert!(matches!(user.undo(), Err(Error::UndoConflict)));
    assert_eq!(user.task(t.id).unwrap(), by_claude, "nothing changed");
    assert_eq!(user.history(t.id).unwrap().len(), events, "no events");
    // Still refused on retry: the user's change is never silently skipped.
    assert!(matches!(user.undo(), Err(Error::UndoConflict)));
}

#[test]
fn mcp_store_cannot_undo() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    let mut mcp = open_mcp(&dir);
    let t = task(&mut user, Scope::General, "A");
    retitle(&mut mcp, t.id, "Claude");

    assert_eq!(mcp.undo().unwrap(), None);
    assert_eq!(mcp.redo().unwrap(), None);
    assert_eq!(user.task(t.id).unwrap().title, "Claude");

    // Even with an undone user group pending, MCP cannot redo it.
    let u = task(&mut user, Scope::General, "U");
    user.undo().unwrap();
    assert_eq!(mcp.redo().unwrap(), None);
    assert!(!exists(&user, u.id));
}

#[test]
fn undo_skips_mcp_group() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    let mut mcp = open_mcp(&dir);
    let mine = task(&mut user, Scope::General, "Mía");
    let theirs = task(&mut user, Scope::General, "Suya");
    retitle(&mut user, mine.id, "Mía editada");
    let by_claude = mcp
        .update_task(
            theirs.id,
            TaskPatch {
                priority: Some(Priority::High),
                ..Default::default()
            },
        )
        .unwrap();

    assert_eq!(user.undo().unwrap().as_deref(), Some("task.edit"));
    assert_eq!(content(user.task(mine.id).unwrap()), content(mine.clone()));
    assert_eq!(user.task(theirs.id).unwrap(), by_claude, "MCP change kept");
}

#[test]
fn undo_move_task_to_scope_keeps_counters() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (a_id, a) = project(&mut store, "AA");
    let (b_id, b) = project(&mut store, "BB");
    let t = task(&mut store, a, "Viajera");
    task(&mut store, b, "b1");
    let dependent = task(&mut store, a, "Dependiente");
    store
        .add_dependency(dependent.id, NewDependency::Task { task_id: t.id })
        .unwrap();

    let moved = store.move_task_to_scope(t.id, b, None).unwrap();
    assert_eq!((moved.scope, moved.number), (b, 2));
    assert_eq!(store.project(b_id).unwrap().next_number, 3);

    assert_eq!(
        store.undo().unwrap().as_deref(),
        Some("task.move_scope")
    );
    assert_eq!(content(store.task(t.id).unwrap()), content(t.clone()));
    assert_eq!(store.display_id(&t).unwrap(), "AA-1");
    let dep = &store.dependencies(dependent.id).unwrap()[0].dep;
    assert_eq!(dep.kind, DependencyKind::Task);
    assert_eq!(dep.target_task_id, Some(t.id));
    // BB-2 is not handed out again; AA's counter is untouched.
    assert_eq!(store.project(b_id).unwrap().next_number, 3);
    assert_eq!(store.project(a_id).unwrap().next_number, 3);

    // Redo moves it again with the number it got the first time.
    assert_eq!(
        store.redo().unwrap(),
        Some("task.move_scope".into())
    );
    assert_eq!(content(store.task(t.id).unwrap()), content(moved.clone()));
    store.undo().unwrap();
    assert_eq!(task(&mut store, b, "b3").number, 3);
}

#[test]
fn undo_archive_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (pid, scope) = project(&mut store, "CX");
    store.archive_project(pid).unwrap();
    assert!(matches!(
        store.create_task(NewTask {
            scope,
            title: "x".into(),
            ..Default::default()
        }),
        Err(Error::Archived)
    ));

    assert_eq!(store.undo().unwrap().as_deref(), Some("project.archive"));
    assert!(store.project(pid).unwrap().archived_at.is_none());
    task(&mut store, scope, "otra vez editable");
}

#[test]
fn redo_conflicts_when_other_origin_changed_field() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    let mut mcp = open_mcp(&dir);
    let t = task(&mut user, Scope::General, "A");
    retitle(&mut user, t.id, "B");
    user.undo().unwrap();
    let by_claude = retitle(&mut mcp, t.id, "Claude");

    assert!(matches!(user.redo(), Err(Error::UndoConflict)));
    assert_eq!(user.task(t.id).unwrap(), by_claude);
}

#[test]
fn undo_delete_phase_moves_tasks_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (_, scope) = project(&mut store, "CX");
    let phases = store.phases(scope).unwrap();
    let (first, doomed) = (phases[0].id, phases[1].id);
    let x = store
        .create_task(NewTask {
            scope,
            title: "x".into(),
            phase_id: Some(doomed),
            ..Default::default()
        })
        .unwrap();
    let y = store
        .create_task(NewTask {
            scope,
            title: "y".into(),
            phase_id: Some(doomed),
            ..Default::default()
        })
        .unwrap();
    store.delete_phase(doomed, first).unwrap();
    assert_eq!(store.task(x.id).unwrap().phase_id, first);

    assert_eq!(store.undo().unwrap().as_deref(), Some("phase.delete"));
    assert_eq!(store.phases(scope).unwrap(), phases);
    assert_eq!(store.task(x.id).unwrap(), x);
    assert_eq!(store.task(y.id).unwrap(), y);
}

#[test]
fn undo_and_redo_of_project_creation_never_reuse_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (pid, scope) = project(&mut store, "CX");
    let t = task(&mut store, scope, "uno");
    store.undo().unwrap(); // task
    store.undo().unwrap(); // project
    assert!(store.project(pid).is_err());
    store.redo().unwrap(); // project
    store.redo().unwrap(); // task
    assert_eq!(store.task(t.id).unwrap(), t);
    assert_eq!(task(&mut store, scope, "dos").number, 2);
}

#[test]
fn undo_refuses_to_delete_row_referenced_by_other_origin() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    let mut mcp = open_mcp(&dir);
    let (_, scope) = project(&mut user, "CX");
    let phase = user.create_phase(scope, "Extra", "#112233").unwrap();
    let theirs = mcp
        .create_task(NewTask {
            scope,
            title: "de Claude".into(),
            phase_id: Some(phase.id),
            ..Default::default()
        })
        .unwrap();

    assert!(matches!(user.undo(), Err(Error::UndoConflict)));
    assert!(user.phases(scope).unwrap().iter().any(|p| p.id == phase.id));
    assert!(exists(&user, theirs.id));
}

/// The move parks the number at 0 when both orders would collide; replaying it
/// backwards and forwards must stay clear of UNIQUE(scope, number) too.
#[test]
fn undo_and_redo_of_parked_move_to_scope() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (_, a) = project(&mut store, "AA");
    let (_, b) = project(&mut store, "BB");
    let first = task(&mut store, a, "a1");
    for i in 2..=5 {
        task(&mut store, a, &format!("a{i}"));
    }
    task(&mut store, b, "b1");
    task(&mut store, b, "b2");
    let moved = store.move_task_to_scope(first.id, b, None).unwrap();
    assert_eq!(moved.number, 3);

    store.undo().unwrap();
    assert_eq!(
        content(store.task(first.id).unwrap()),
        content(first.clone())
    );
    store.redo().unwrap();
    assert_eq!(
        content(store.task(first.id).unwrap()),
        content(moved.clone())
    );
}

/// `updated_at` is bookkeeping: MCP touching another field of the same task does
/// not block undoing the user's edit (a real overwrite still does, see above).
#[test]
fn undo_ignores_updated_at_bumped_by_other_origin() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    let mut mcp = open_mcp(&dir);
    let t = task(&mut user, Scope::General, "A");
    retitle(&mut user, t.id, "B");
    let by_claude = mcp
        .update_task(
            t.id,
            TaskPatch {
                priority: Some(Priority::High),
                ..Default::default()
            },
        )
        .unwrap();

    assert_eq!(user.undo().unwrap().as_deref(), Some("task.edit"));
    let now = user.task(t.id).unwrap();
    assert_eq!(now.title, "A");
    assert_eq!(now.priority, Priority::High, "MCP change kept");
    assert_eq!(now.updated_at, by_claude.updated_at, "not rewound");
}

/// Undoing a move to another scope must not collide with numbers the target
/// handed out to someone else since: the move always parks at 0 on the way.
#[test]
fn undo_move_to_scope_after_other_origin_took_old_number_in_target() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    let mut mcp = open_mcp(&dir);
    let (_, cx) = project(&mut user, "CX");
    let (_, bb) = project(&mut user, "BB");
    let mut last = task(&mut user, cx, "cx1");
    for i in 2..=5 {
        last = task(&mut user, cx, &format!("cx{i}"));
    }
    task(&mut user, bb, "bb1");
    task(&mut user, bb, "bb2");
    let moved = user.move_task_to_scope(last.id, bb, None).unwrap();
    assert_eq!(user.display_id(&moved).unwrap(), "BB-3");
    assert_eq!(task(&mut mcp, bb, "bb4").number, 4);
    assert_eq!(task(&mut mcp, bb, "bb5").number, 5);

    assert_eq!(
        user.undo().unwrap().as_deref(),
        Some("task.move_scope")
    );
    let back = user.task(last.id).unwrap();
    assert_eq!(user.display_id(&back).unwrap(), "CX-5");
    assert_eq!(content(back), content(last));
}

/// Rows without a foreign key to their project (notes, labels, tasks, phases use
/// `scope`) still block undoing the project's creation when another origin
/// added them: the undo would leave them orphaned.
#[test]
fn undo_create_project_conflicts_with_rows_added_by_other_origin() {
    for kind in ["note", "label", "phase", "task"] {
        let dir = tempfile::tempdir().unwrap();
        let mut user = open(&dir);
        let mut mcp = open_mcp(&dir);
        let c = user
            .create_collection(NewCollection {
                name: "Col".into(),
                symbol: "folder".into(),
                color: "#3B82F6".into(),
            })
            .unwrap();
        let p = user
            .create_project(NewProject {
                collection_id: c.id,
                name: "Proyecto".into(),
                key: "CX".into(),
                symbol: "rocket".into(),
            })
            .unwrap();
        let scope = Scope::Project(p.id);
        match kind {
            "note" => drop(mcp.create_note(scope, "de Claude").unwrap()),
            "label" => drop(mcp.create_label(scope, "suya", "#112233").unwrap()),
            "phase" => drop(mcp.create_phase(scope, "Extra", "#112233").unwrap()),
            _ => drop(task(&mut mcp, scope, "de Claude")),
        }
        let notes = user.list_notes(scope).unwrap();
        let labels = user.list_labels(scope).unwrap();
        let phases = user.phases(scope).unwrap();
        let project = user.project(p.id).unwrap();

        assert!(matches!(user.undo(), Err(Error::UndoConflict)), "{kind}");
        assert_eq!(user.project(p.id).unwrap(), project, "{kind}");
        assert_eq!(user.phases(scope).unwrap(), phases, "{kind}");
        assert_eq!(user.list_notes(scope).unwrap(), notes, "{kind}");
        assert_eq!(user.list_labels(scope).unwrap(), labels, "{kind}");
    }
}

#[test]
fn delete_label_strips_it_from_tasks_and_undo_restores_both() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let (pid, scope) = project(&mut store, "CX");
    let bug = store.create_label(scope, "bug", "#EF4444").unwrap();
    let ui = store.create_label(scope, "ui", "#3B82F6").unwrap();
    let general = store
        .create_label(Scope::General, "bug", "#EF4444")
        .unwrap();
    let mut tagged = Vec::new();
    for title in ["a", "b"] {
        let t = task(&mut store, scope, title);
        tagged.push(
            store
                .update_task(
                    t.id,
                    TaskPatch {
                        label_ids: Some(vec![ui.id, bug.id]),
                        ..Default::default()
                    },
                )
                .unwrap(),
        );
    }
    store.archive_task(tagged[1].id, false).unwrap();
    let archived = store.task(tagged[1].id).unwrap();
    let untouched = task(&mut store, scope, "sin etiquetas");

    store.delete_label(bug.id).unwrap();
    assert_eq!(store.list_labels(scope).unwrap(), vec![ui.clone()]);
    assert_eq!(
        store.list_labels(Scope::General).unwrap(),
        vec![general.clone()]
    );
    for t in [&tagged[0], &archived] {
        assert_eq!(
            store.task(t.id).unwrap().label_ids,
            vec![ui.id],
            "{}",
            t.title
        );
    }
    assert_eq!(store.task(untouched.id).unwrap(), untouched);

    // One ⌘Z brings back the label and every task's label_ids.
    assert_eq!(store.undo().unwrap().as_deref(), Some("label.delete"));
    let mut labels = store.list_labels(scope).unwrap();
    labels.sort_by_key(|l| l.name.clone());
    assert_eq!(labels, vec![bug.clone(), ui.clone()]);
    assert_eq!(
        content(store.task(tagged[0].id).unwrap()),
        content(tagged[0].clone())
    );
    assert_eq!(
        content(store.task(archived.id).unwrap()),
        content(archived.clone())
    );
    store.redo().unwrap();
    assert_eq!(store.list_labels(scope).unwrap(), vec![ui.clone()]);

    // Archived projects are read-only.
    store.archive_project(pid).unwrap();
    assert!(matches!(store.delete_label(ui.id), Err(Error::Archived)));
    assert!(matches!(
        store.delete_label(Id::new()),
        Err(Error::NotFound { .. })
    ));
}

#[test]
fn mcp_write_between_undo_and_redo_keeps_redo() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    let mut mcp = open_mcp(&dir);
    let t = task(&mut user, Scope::General, "A");
    let b = retitle(&mut user, t.id, "B");
    user.undo().unwrap();
    task(&mut mcp, Scope::General, "de Claude");
    retitle(&mut mcp, t.id, "A"); // a no-op for MCP too

    assert_eq!(user.redo().unwrap().as_deref(), Some("task.edit"));
    assert_eq!(user.task(t.id).unwrap().title, b.title);
}

#[test]
fn noop_user_write_keeps_redo() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    let t = task(&mut user, Scope::General, "A");
    retitle(&mut user, t.id, "B");
    user.undo().unwrap();
    // Same value: records nothing, so it is not fresh work.
    retitle(&mut user, t.id, "A");

    assert_eq!(user.redo().unwrap().as_deref(), Some("task.edit"));
    assert_eq!(user.task(t.id).unwrap().title, "B");
}

#[test]
fn redo_conflicts_on_unique_collision() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    let mut mcp = open_mcp(&dir);
    let (pid, _) = project(&mut user, "CX");
    user.undo().unwrap(); // the project
    let (theirs, _) = project(&mut mcp, "CX");

    assert!(matches!(user.redo(), Err(Error::UndoConflict)));
    assert!(user.project(pid).is_err(), "nothing re-applied");
    assert_eq!(user.project(theirs).unwrap().key, "CX");
}

fn make_collection(store: &mut Store, name: &str) {
    store
        .create_collection(NewCollection {
            name: name.into(),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap();
}

#[test]
fn labels_follow_undo_and_redo() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    assert_eq!(store.undo_label().unwrap(), None);
    assert_eq!(store.redo_label().unwrap(), None);
    make_collection(&mut store, "Trabajo");
    assert_eq!(
        store.undo_label().unwrap().as_deref(),
        Some("collection.create")
    );
    assert_eq!(store.redo_label().unwrap(), None);
    store.undo().unwrap();
    assert_eq!(
        store.redo_label().unwrap().as_deref(),
        Some("collection.create")
    );
    assert_eq!(store.undo_label().unwrap(), None);
}

#[test]
fn labels_skip_mcp_groups() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    let mut mcp = open_mcp(&dir);
    make_collection(&mut user, "A");
    make_collection(&mut mcp, "B");
    assert_eq!(
        user.undo_label().unwrap().as_deref(),
        Some("collection.create")
    );
    let (_, scope) = project(&mut user, "ZZ");
    let t = task(&mut user, scope, "t");
    retitle(&mut user, t.id, "u");
    let expected = user.undo_label().unwrap();
    assert!(expected.is_some());
    assert_ne!(expected.as_deref(), Some("collection.create"));
    // The MCP's newest action is not what the user would undo.
    make_collection(&mut mcp, "C");
    assert_eq!(user.undo_label().unwrap(), expected);
}

#[test]
fn labels_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    make_collection(&mut store, "A");
    make_collection(&mut store, "B");
    store.undo().unwrap();
    let conn = rusqlite::Connection::open(dir.path().join("strata.db")).unwrap();
    let groups = |c: &rusqlite::Connection| -> i64 {
        c.query_row("SELECT COUNT(*) FROM undo_groups", [], |r| r.get(0))
            .unwrap()
    };
    let before = groups(&conn);
    let v0 = store.data_version().unwrap();
    store.undo_label().unwrap();
    store.redo_label().unwrap();
    assert_eq!(groups(&conn), before);
    assert_eq!(store.data_version().unwrap(), v0);
    // Nothing was applied: redo still has its target.
    assert!(store.redo().unwrap().is_some());
}

#[test]
fn mcp_store_has_no_labels() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    make_collection(&mut user, "A");
    user.undo().unwrap();
    let mcp = open_mcp(&dir);
    assert_eq!(mcp.undo_label().unwrap(), None);
    assert_eq!(mcp.redo_label().unwrap(), None);
}

fn collection(store: &mut Store) {
    store
        .create_collection(NewCollection { name: "C".into(), symbol: "folder".into(), color: "#3B82F6".into() })
        .unwrap();
}

#[test]
fn labels_are_codes() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    collection(&mut store);
    assert_eq!(store.undo_label().unwrap().as_deref(), Some("collection.create"));
}

#[test]
fn undo_of_label_is_prefixed() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    collection(&mut store);
    assert_eq!(store.undo().unwrap().as_deref(), Some("collection.create"));
    assert_eq!(store.redo_label().unwrap().as_deref(), Some("collection.create"));
    let conn = rusqlite::Connection::open(dir.path().join("strata.db")).unwrap();
    let label: String = conn
        .query_row("SELECT label FROM undo_groups WHERE undo_of IS NOT NULL", [], |r| r.get(0))
        .unwrap();
    assert_eq!(label, "undo:collection.create");
}

#[test]
fn old_text_labels_pass_through() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    collection(&mut store);
    let conn = rusqlite::Connection::open(dir.path().join("strata.db")).unwrap();
    conn.execute("UPDATE undo_groups SET label = 'Crear tarea'", []).unwrap();
    assert_eq!(store.undo_label().unwrap().as_deref(), Some("Crear tarea"));
}

#[test]
fn every_undo_code_has_english() {
    for c in strata_core::UNDO_CODES {
        assert!(strata_core::undo_english(c).is_some(), "{c}");
    }
}
