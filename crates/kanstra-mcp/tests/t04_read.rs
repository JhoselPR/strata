mod common;
use common::{call, new_server, seed};
use kanstra_core::{NewDependency, Origin, Scope, Store, TaskPatch};
use serde_json::{json, Value};

fn ok(r: &Value) -> &Value {
    assert_eq!(r["isError"], false, "unexpected error: {r}");
    &r["structuredContent"]
}

fn items(r: &Value) -> &Vec<Value> {
    ok(r)["items"].as_array().unwrap()
}

#[test]
fn search_finds_task_with_display_id() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(&t.server, "search", json!({"query": "webhook"}));
    let it = items(&r);
    assert_eq!(it.len(), 1);
    assert_eq!(it[0]["kind"], "task");
    assert_eq!(it[0]["display_id"], "CX-1");
    assert_eq!(it[0]["title"], "Fix webhook");
    assert_eq!(it[0]["archived"], false);
    let r = call(&t.server, "search", json!({"query": "cortex"}));
    let it = items(&r);
    assert_eq!(it[0]["kind"], "project");
    assert!(it[0].get("display_id").is_none());
    let r = call(&t.server, "search", json!({"query": "Fix", "limit": 0}));
    assert!(items(&r).is_empty());
}

#[test]
fn get_project_returns_context_phases_and_summary() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(&t.server, "get_project", json!({"project": "cx"}));
    let p = ok(&r);
    assert_eq!(p["key"], "CX");
    assert_eq!(p["collection"], "Work");
    assert_eq!(p["summary"]["total"], 2);
    assert_eq!(p["summary"]["open"], 2);
    let phases: Vec<&str> = p["phases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["name"].as_str().unwrap())
        .collect();
    assert!(phases.contains(&"Revisión") && phases.contains(&"Entrega"));
    assert_eq!(p["labels"], json!(["bug"]));

    let r = call(&t.server, "list_collections", json!({}));
    assert_eq!(items(&r)[0]["projects"], json!(["CX"]));
    let r = call(&t.server, "list_projects", json!({}));
    let it = items(&r);
    assert_eq!(it.len(), 1);
    assert_eq!(it[0]["key"], "CX");
    assert_eq!(it[0]["collection"], "Work");
    assert_eq!(it[0]["summary"]["total"], 2);
    let r = call(&t.server, "get_project", json!({"project": "ZZ"}));
    assert_eq!(r["isError"], true);
}

#[test]
fn list_tasks_filters_by_scope_phase_labels_and_week() {
    let t = new_server();
    let s = seed(t.dir.path());
    let today = chrono::Local::now().date_naive();
    {
        let mut st = Store::open(t.dir.path(), Origin::User).unwrap();
        st.update_task(
            s.cx2.id,
            TaskPatch {
                due_date: Some(Some(today)),
                ..Default::default()
            },
        )
        .unwrap();
        let rev = s.phases.iter().find(|p| p.name == "Revisión").unwrap();
        st.move_task(
            s.cx1.id,
            kanstra_core::MoveTo {
                phase_id: rev.id,
                before: None,
            },
            true,
        )
        .unwrap();
    }
    let ids = |r: &Value| -> Vec<String> {
        items(r)
            .iter()
            .map(|x| x["display_id"].as_str().unwrap().to_owned())
            .collect()
    };
    let all = call(&t.server, "list_tasks", json!({}));
    assert_eq!(ids(&all).len(), 3);
    let r = call(&t.server, "list_tasks", json!({"scope": "general"}));
    assert_eq!(ids(&r), vec!["GEN-1"]);
    let r = call(&t.server, "list_tasks", json!({"scope": "CX"}));
    assert_eq!(ids(&r).len(), 2);
    let r = call(
        &t.server,
        "list_tasks",
        json!({"scope": "CX", "phase": "revis"}),
    );
    assert_eq!(ids(&r), vec!["CX-1"]);
    assert_eq!(items(&r)[0]["phase"], "Revisión");
    assert_eq!(items(&r)[0]["labels"], json!(["bug"]));
    assert_eq!(items(&r)[0]["assignee"], "Ana");
    let r = call(
        &t.server,
        "list_tasks",
        json!({"scope": "CX", "labels": ["BUG"]}),
    );
    assert_eq!(ids(&r), vec!["CX-1"]);
    let r = call(
        &t.server,
        "list_tasks",
        json!({"scope": "CX", "labels": ["nope"]}),
    );
    assert!(ids(&r).is_empty());
    let r = call(&t.server, "list_tasks", json!({"this_week": true}));
    assert_eq!(ids(&r), vec!["CX-2"]);
    let r = call(&t.server, "list_tasks", json!({"assignee": "ana"}));
    assert_eq!(ids(&r), vec!["CX-1"]);
}

#[test]
fn list_tasks_phase_without_scope_is_invalid_args() {
    let t = new_server();
    seed(t.dir.path());
    for args in [json!({"phase": "Hecho"}), json!({"labels": ["bug"]})] {
        let r = call(&t.server, "list_tasks", args);
        assert_eq!(r["isError"], true);
        assert!(r["content"][0]["text"].as_str().unwrap().contains("scope"));
    }
}

#[test]
fn get_task_includes_checklist_and_dependencies() {
    let t = new_server();
    let s = seed(t.dir.path());
    {
        let mut st = Store::open(t.dir.path(), Origin::User).unwrap();
        st.add_checklist_item(s.cx1.id, "write test").unwrap();
        st.add_dependency(
            s.cx1.id,
            NewDependency::External {
                text: "vendor reply".into(),
            },
        )
        .unwrap();
    }
    let r = call(&t.server, "get_task", json!({"task": "cx-1"}));
    let d = ok(&r);
    assert_eq!(d["task"]["display_id"], "CX-1");
    assert_eq!(d["checklist"][0]["text"], "write test");
    assert_eq!(d["dependencies"][0]["label"], "vendor reply");
    assert_eq!(d["pending_dependencies"], 1);
    let r = call(&t.server, "get_task", json!({"task": "CX-99"}));
    assert_eq!(r["isError"], true);
}

#[test]
fn calendar_defaults_to_this_week() {
    let t = new_server();
    let s = seed(t.dir.path());
    let today = chrono::Local::now().date_naive();
    {
        let mut st = Store::open(t.dir.path(), Origin::User).unwrap();
        st.update_task(
            s.cx1.id,
            TaskPatch {
                due_date: Some(Some(today)),
                ..Default::default()
            },
        )
        .unwrap();
    }
    let r = call(&t.server, "calendar_week", json!({}));
    let c = ok(&r);
    let mon =
        today - chrono::Duration::days(today.format("%u").to_string().parse::<i64>().unwrap() - 1);
    assert_eq!(c["week_start"], mon.to_string());
    assert_eq!(c["week_end"], (mon + chrono::Duration::days(6)).to_string());
    assert_eq!(c["items"].as_array().unwrap().len(), 1);
    assert_eq!(c["items"][0]["display_id"], "CX-1");
    assert_eq!(c["items"][0]["from"], today.to_string());
    assert_eq!(c["items"][0]["done"], false);
    let r = call(
        &t.server,
        "calendar_week",
        json!({"date": "2001-01-03", "scope": "general"}),
    );
    assert_eq!(ok(&r)["week_start"], "2001-01-01");
    assert_eq!(ok(&r)["week_end"], "2001-01-07");
    assert!(ok(&r)["items"].as_array().unwrap().is_empty());
}

#[test]
fn archived_project_readable_and_marked() {
    let t = new_server();
    let s = seed(t.dir.path());
    {
        let mut st = Store::open(t.dir.path(), Origin::User).unwrap();
        st.create_note(Scope::Project(s.project), "Plan").unwrap();
        st.archive_project(s.project).unwrap();
    }
    let r = call(&t.server, "list_projects", json!({}));
    assert!(items(&r).is_empty());
    let r = call(
        &t.server,
        "list_projects",
        json!({"include_archived": true}),
    );
    assert_eq!(items(&r)[0]["archived"], true);
    let r = call(&t.server, "get_project", json!({"project": "CX"}));
    assert_eq!(ok(&r)["archived"], true);
    let r = call(&t.server, "get_task", json!({"task": "CX-1"}));
    assert_eq!(ok(&r)["task"]["display_id"], "CX-1");
    let r = call(&t.server, "list_tasks", json!({"scope": "CX"}));
    assert!(items(&r).is_empty());
    let r = call(
        &t.server,
        "list_tasks",
        json!({"scope": "CX", "include_archived": true}),
    );
    assert_eq!(items(&r).len(), 2);
    let r = call(&t.server, "list_notes", json!({"scope": "CX"}));
    assert_eq!(items(&r)[0]["title"], "Plan");
    let id = items(&r)[0]["id"].as_str().unwrap().to_owned();
    let r = call(&t.server, "get_note", json!({"note": id}));
    assert_eq!(ok(&r)["scope"], "CX");
    let r = call(&t.server, "search", json!({"query": "webhook"}));
    assert_eq!(items(&r)[0]["archived"], true);
}

#[test]
fn people_and_history() {
    let t = new_server();
    let s = seed(t.dir.path());
    {
        let mut st = Store::open(t.dir.path(), Origin::Mcp).unwrap();
        st.update_task(
            s.cx1.id,
            TaskPatch {
                title: Some("Renamed".into()),
                ..Default::default()
            },
        )
        .unwrap();
    }
    let r = call(&t.server, "list_people", json!({}));
    assert_eq!(items(&r), &vec![json!({"name": "Ana"})]);
    let r = call(&t.server, "task_history", json!({"task": "CX-1"}));
    let it = items(&r);
    assert_eq!(it[0]["origin"], "mcp");
    let title = it.iter().find(|e| e["field"] == "title").unwrap();
    assert_eq!(title["origin"], "mcp");
    assert_eq!(title["old"], "Fix webhook");
    assert_eq!(title["new"], "Renamed");
    assert_eq!(it.last().unwrap()["origin"], "user");
    assert!(it.len() <= 50);
}

#[test]
fn reads_write_nothing() {
    let t = new_server();
    let s = seed(t.dir.path());
    let (task_ids, project, note) = {
        let mut st = Store::open(t.dir.path(), Origin::User).unwrap();
        let n = st.create_note(Scope::General, "N").unwrap();
        (vec![s.cx1.id, s.cx2.id, s.gen1.id], s.project, n)
    };
    let snapshot = || {
        let st = Store::open(t.dir.path(), Origin::User).unwrap();
        let mut v: Vec<usize> = task_ids
            .iter()
            .map(|id| st.history(*id).unwrap().len())
            .collect();
        v.push(st.history(project).unwrap().len());
        v.push(st.history(note.id).unwrap().len());
        v.push(st.list_tasks(&Default::default()).unwrap().len());
        v
    };
    let before = snapshot();
    let calls = [
        ("search", json!({"query": "Fix"})),
        ("list_collections", json!({})),
        ("list_projects", json!({"include_archived": true})),
        ("get_project", json!({"project": "CX"})),
        ("list_tasks", json!({})),
        ("get_task", json!({"task": "CX-1"})),
        ("calendar_week", json!({})),
        ("list_notes", json!({"scope": "general"})),
        ("get_note", json!({"note": note.id.to_string()})),
        ("list_people", json!({})),
        ("task_history", json!({"task": "CX-1"})),
    ];
    for (name, args) in calls {
        let r = call(&t.server, name, args);
        assert_eq!(r["isError"], false, "{name}: {r}");
    }
    assert_eq!(before, snapshot());
    let mut st = Store::open(t.dir.path(), Origin::User).unwrap();
    // The newest undo target is still the user's own last action.
    assert_eq!(st.undo().unwrap().as_deref(), Some("Crear nota"));
}
