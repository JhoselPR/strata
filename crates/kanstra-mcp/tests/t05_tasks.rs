mod common;
use common::{call, new_server, seed};
use kanstra_core::{Origin, PhaseRules, Scope, Store};
use serde_json::{json, Value};

fn ok(r: &Value) -> &Value {
    assert_eq!(r["isError"], false, "unexpected error: {r}");
    &r["structuredContent"]
}

fn err_text(r: &Value) -> String {
    assert_eq!(r["isError"], true, "expected error: {r}");
    r["content"][0]["text"].as_str().unwrap().to_owned()
}

fn origins(dir: &std::path::Path, task: kanstra_core::Id) -> Vec<(String, &'static str)> {
    let s = Store::open(dir, Origin::User).unwrap();
    s.history(task)
        .unwrap()
        .into_iter()
        .map(|e| {
            (
                e.field,
                match e.origin {
                    Origin::User => "user",
                    Origin::Mcp => "mcp",
                },
            )
        })
        .collect()
}

#[test]
fn create_and_quick_add_record_origin_mcp() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(
        &t.server,
        "create_task",
        json!({"scope": "cx", "title": "New one", "description": "Body", "priority": "urgent", "labels": ["bug"],
               "assignee": "Ana", "due_date": "2030-05-01", "phase": "En curso"}),
    );
    let v = ok(&r);
    assert_eq!(v["display_id"], "CX-3");
    assert_eq!(v["description"], "Body");
    assert_eq!(v["priority"], "urgent");
    assert_eq!(v["labels"], json!(["bug"]));
    assert_eq!(v["assignee"], "Ana");
    assert_eq!(v["due_date"], "2030-05-01");
    assert_eq!(v["phase"], "En curso");
    let id: kanstra_core::Id = v["id"].as_str().unwrap().parse().unwrap();
    let h = origins(t.dir.path(), id);
    assert!(!h.is_empty() && h.iter().all(|(_, o)| *o == "mcp"), "{h:?}");

    let r = call(
        &t.server,
        "quick_add",
        json!({"text": "Call dentist #newlabel", "scope": "cx"}),
    );
    let v = ok(&r);
    assert_eq!(v["task"]["title"], "Call dentist");
    assert!(v["unresolved"].is_array());
    let id: kanstra_core::Id = v["task"]["id"].as_str().unwrap().parse().unwrap();
    let h = origins(t.dir.path(), id);
    assert!(!h.is_empty() && h.iter().all(|(_, o)| *o == "mcp"), "{h:?}");

    // General by default, unknown label refused
    let r = call(&t.server, "create_task", json!({"title": "G"}));
    assert_eq!(ok(&r)["project"], Value::Null);
    let r = call(
        &t.server,
        "create_task",
        json!({"title": "G", "labels": ["nope"]}),
    );
    assert!(err_text(&r).contains("unknown label"));
}

#[test]
fn update_distinguishes_absent_and_null() {
    let t = new_server();
    let s = seed(t.dir.path());
    let r = call(
        &t.server,
        "update_task",
        json!({"task": "CX-1", "due_date": "2030-01-02", "start_date": "2030-01-01"}),
    );
    assert_eq!(ok(&r)["due_date"], "2030-01-02");
    let r = call(
        &t.server,
        "update_task",
        json!({"task": "CX-1", "title": "Renamed", "pinned": true}),
    );
    let v = ok(&r);
    assert_eq!(v["due_date"], "2030-01-02");
    assert_eq!(v["assignee"], "Ana");
    assert_eq!(v["title"], "Renamed");
    assert_eq!(v["pinned"], true);
    let r = call(
        &t.server,
        "update_task",
        json!({"task": "CX-1", "due_date": null, "assignee": null}),
    );
    let v = ok(&r);
    assert_eq!(v["due_date"], Value::Null);
    assert_eq!(v["assignee"], Value::Null);
    assert_eq!(v["start_date"], "2030-01-01");
    let r = call(
        &t.server,
        "update_task",
        json!({"task": "CX-1", "labels": []}),
    );
    assert_eq!(ok(&r)["labels"], json!([]));
    let r = call(
        &t.server,
        "update_task",
        json!({"task": "CX-1", "labels": null}),
    );
    assert!(err_text(&r).contains("labels"));
    let r = call(
        &t.server,
        "update_task",
        json!({"task": "CX-1", "title": null}),
    );
    assert_eq!(r["isError"], true);
    let _ = s;
}

#[test]
fn unknown_argument_is_rejected() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(
        &t.server,
        "update_task",
        json!({"task": "CX-1", "due": "2030-01-01"}),
    );
    let m = err_text(&r);
    assert!(m.contains("unknown argument: due"), "{m}");
    assert!(m.contains("due_date"), "{m}");
}

#[test]
fn move_rule_violation_is_explained_and_force_records_override() {
    let t = new_server();
    let s = seed(t.dir.path());
    {
        let mut u = Store::open(t.dir.path(), Origin::User).unwrap();
        let rev = s.phases.iter().find(|p| p.name == "Revisión").unwrap().id;
        let ent = s.phases.iter().find(|p| p.name == "Entrega").unwrap().id;
        u.set_phase_rules(
            ent,
            PhaseRules {
                only_from: vec![rev],
                ..Default::default()
            },
        )
        .unwrap();
    }
    let r = call(
        &t.server,
        "move_task",
        json!({"task": "CX-1", "phase": "Entrega"}),
    );
    let m = err_text(&r);
    assert!(m.contains("only accepts tasks from"), "{m}");
    assert!(m.contains("force: true"), "{m}");
    let r = call(
        &t.server,
        "move_task",
        json!({"task": "CX-1", "phase": "Entrega", "force": true}),
    );
    assert_eq!(ok(&r)["phase"], "Entrega");
    let h = origins(t.dir.path(), s.cx1.id);
    assert!(
        h.iter().any(|(f, o)| f == "rule_override" && *o == "mcp"),
        "{h:?}"
    );
}

#[test]
fn move_before_and_scope_checks() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(
        &t.server,
        "move_task",
        json!({"task": "CX-2", "phase": "Por hacer", "before": "CX-1"}),
    );
    ok(&r);
    let r = call(
        &t.server,
        "move_task",
        json!({"task": "CX-2", "phase": "Por hacer", "before": "GEN-1"}),
    );
    assert!(err_text(&r).contains("same"));
}

#[test]
fn complete_moves_to_done_phase() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(&t.server, "complete_task", json!({"task": "cx-1"}));
    let v = ok(&r);
    assert_eq!(v["phase"], "Hecho");
    assert_eq!(v["phase_done"], true);
}

#[test]
fn archive_restore_and_move_to_project() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(&t.server, "archive_task", json!({"task": "CX-2"}));
    assert_eq!(ok(&r)["archived"], true);
    let r = call(&t.server, "restore_task", json!({"task": "CX-2"}));
    assert_eq!(ok(&r)["archived"], false);
    let r = call(
        &t.server,
        "move_task_to_project",
        json!({"task": "GEN-1", "scope": "CX", "phase": "En curso"}),
    );
    let v = ok(&r);
    assert_eq!(v["project"], "CX");
    assert_eq!(v["phase"], "En curso");
    assert_eq!(v["display_id"], "CX-3");
}

#[test]
fn archived_project_write_is_refused() {
    let t = new_server();
    let s = seed(t.dir.path());
    Store::open(t.dir.path(), Origin::User)
        .unwrap()
        .archive_project(s.project)
        .unwrap();
    let r = call(
        &t.server,
        "update_task",
        json!({"task": "CX-1", "title": "x"}),
    );
    assert!(err_text(&r).contains("archived"));
    let r = call(
        &t.server,
        "create_task",
        json!({"scope": "CX", "title": "x"}),
    );
    assert!(err_text(&r).contains("archived"));
}

#[test]
fn user_undo_skips_mcp_changes() {
    let t = new_server();
    seed(t.dir.path());
    let mut u = Store::open(t.dir.path(), Origin::User).unwrap();
    let a = u
        .create_task(kanstra_core::NewTask {
            scope: Scope::General,
            title: "A".into(),
            ..Default::default()
        })
        .unwrap();
    call(
        &t.server,
        "update_task",
        json!({"task": "CX-2", "title": "B edited"}),
    );
    u.undo().unwrap();
    assert!(
        u.task(a.id).is_err()
            || u.list_tasks(&Default::default())
                .unwrap()
                .iter()
                .all(|x| x.id != a.id)
    );
    let b = u.task_by_display_id("CX-2").unwrap();
    assert_eq!(b.title, "B edited");
}

#[test]
fn out_of_range_due_date_is_refused() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(
        &t.server,
        "create_task",
        json!({"title": "far", "due_date": "2300-01-01"}),
    );
    assert_eq!(r["isError"], true);
    let r = call(
        &t.server,
        "update_task",
        json!({"task": "CX-1", "due_date": "2300-01-01"}),
    );
    assert_eq!(r["isError"], true);
    let u = Store::open(t.dir.path(), Origin::User).unwrap();
    assert!(u
        .list_tasks(&Default::default())
        .unwrap()
        .iter()
        .all(|x| x.title != "far"));
    assert_eq!(u.task_by_display_id("CX-1").unwrap().due_date, None);
}

/// The example in quick_add's description, run verbatim, must do what it shows.
#[test]
fn quick_add_documented_example_works() {
    let t = new_server();
    seed(t.dir.path());
    let list = common::rpc(&t.server, "tools/list", json!({}));
    let desc = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["name"] == "quick_add")
        .unwrap()["description"]
        .as_str()
        .unwrap()
        .to_owned();
    let start = desc
        .find("Example: \"")
        .unwrap_or_else(|| panic!("no example in: {desc}"))
        + "Example: \"".len();
    let example = &desc[start..start + desc[start..].find('"').unwrap()];
    let r = call(&t.server, "quick_add", json!({"text": example}));
    let v = &ok(&r)["task"];
    let tomorrow = chrono::Local::now().date_naive() + chrono::Duration::days(1);
    assert_eq!(v["title"], "Pagar factura", "{example}");
    assert_eq!(v["priority"], "high");
    assert_eq!(v["labels"], json!(["finanzas"]));
    assert_eq!(v["due_date"], tomorrow.to_string());
    assert_eq!(ok(&r)["unresolved"], json!([]));
}
