mod common;
use common::{call, new_server, seed};
use serde_json::{json, Value};

fn ok(r: &Value) -> &Value {
    assert_eq!(r["isError"], false, "unexpected error: {r}");
    &r["structuredContent"]
}

fn err_text(r: &Value) -> String {
    assert_eq!(r["isError"], true, "expected error: {r}");
    r["content"][0]["text"].as_str().unwrap().to_owned()
}

#[test]
fn checklist_add_and_toggle() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(
        &t.server,
        "add_checklist_item",
        json!({"task": "cx-1", "text": "Write test"}),
    );
    let v = ok(&r);
    assert_eq!(v["task"]["display_id"], "CX-1");
    assert_eq!(v["checklist"][0]["text"], "Write test");
    assert_eq!(v["checklist"][0]["done"], false);
    let item = v["checklist"][0]["id"].as_str().unwrap().to_owned();

    let r = call(
        &t.server,
        "set_checklist_item",
        json!({"item": item, "done": true}),
    );
    assert_eq!(ok(&r)["checklist"][0]["done"], true);
    let r = call(
        &t.server,
        "set_checklist_item",
        json!({"item": item, "text": "Renamed", "done": false}),
    );
    let v = ok(&r);
    assert_eq!(v["checklist"][0]["text"], "Renamed");
    assert_eq!(v["checklist"][0]["done"], false);

    // needs at least one of done/text
    let r = call(&t.server, "set_checklist_item", json!({"item": item}));
    err_text(&r);
    // not a UUID
    let r = call(
        &t.server,
        "set_checklist_item",
        json!({"item": "abc", "done": true}),
    );
    err_text(&r);
    // unknown UUID
    let r = call(
        &t.server,
        "set_checklist_item",
        json!({"item": "00000000-0000-4000-8000-000000000000", "done": true}),
    );
    assert!(err_text(&r).contains("not found"));
}

#[test]
fn dependency_kinds_and_exactly_one_target() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(
        &t.server,
        "add_dependency",
        json!({"task": "CX-1", "person": "Ana", "note": "needs review"}),
    );
    let v = ok(&r);
    assert_eq!(v["dependencies"][0]["kind"], "person");
    assert_eq!(v["pending_dependencies"], 1);
    let r = call(
        &t.server,
        "add_dependency",
        json!({"task": "CX-1", "external": "Vendor reply"}),
    );
    assert_eq!(ok(&r)["dependencies"][1]["kind"], "external");
    let r = call(
        &t.server,
        "add_dependency",
        json!({"task": "CX-1", "on_task": "CX-2"}),
    );
    let v = ok(&r);
    assert_eq!(v["dependencies"][2]["kind"], "task");
    assert_eq!(v["pending_dependencies"], 3);

    let dep = v["dependencies"][1]["id"].as_str().unwrap().to_owned();
    let r = call(
        &t.server,
        "set_dependency_resolved",
        json!({"dependency": dep, "resolved": true}),
    );
    let v = ok(&r);
    assert_eq!(v["dependencies"][1]["resolved"], true);
    assert_eq!(v["pending_dependencies"], 2);

    // task dependencies resolve themselves
    let dep = v["dependencies"][2]["id"].as_str().unwrap().to_owned();
    let r = call(
        &t.server,
        "set_dependency_resolved",
        json!({"dependency": dep, "resolved": true}),
    );
    err_text(&r);

    for args in [
        json!({"task": "CX-1"}),
        json!({"task": "CX-1", "person": "Ana", "external": "x"}),
        json!({"task": "CX-1", "external": "x", "on_task": "CX-2"}),
        json!({"task": "CX-1", "external": "x", "note": "n"}),
        json!({"task": "CX-1", "on_task": "CX-2", "note": "n"}),
        json!({"task": "CX-1", "person": "Nobody"}),
    ] {
        let r = call(&t.server, "add_dependency", args.clone());
        err_text(&r);
    }
    let r = call(
        &t.server,
        "set_dependency_resolved",
        json!({"dependency": "nope", "resolved": true}),
    );
    err_text(&r);
}

#[test]
fn dependency_cycle_is_explained() {
    let t = new_server();
    seed(t.dir.path());
    ok(&call(
        &t.server,
        "add_dependency",
        json!({"task": "CX-1", "on_task": "CX-2"}),
    ));
    let r = call(
        &t.server,
        "add_dependency",
        json!({"task": "CX-2", "on_task": "CX-1"}),
    );
    assert!(err_text(&r).contains("cycle"));
}

#[test]
fn cross_project_task_dependency_refused() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(
        &t.server,
        "add_dependency",
        json!({"task": "CX-1", "on_task": "GEN-1"}),
    );
    err_text(&r);
}

#[test]
fn reminder_settings_roundtrip() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(
        &t.server,
        "set_reminder",
        json!({"task": "CX-1", "reminder": 2}),
    );
    assert_eq!(ok(&r)["task"]["reminder"], "2 days before");
    let r = call(
        &t.server,
        "set_reminder",
        json!({"task": "CX-1", "reminder": 0}),
    );
    assert_eq!(ok(&r)["task"]["reminder"], "0 days before");
    let r = call(
        &t.server,
        "set_reminder",
        json!({"task": "CX-1", "reminder": "off"}),
    );
    assert_eq!(ok(&r)["task"]["reminder"], "off");
    let r = call(
        &t.server,
        "set_reminder",
        json!({"task": "CX-1", "reminder": "default"}),
    );
    assert_eq!(ok(&r)["task"]["reminder"], "default");
    for bad in [
        json!(31),
        json!(-1),
        json!("weekly"),
        json!(2.5),
        Value::Null,
    ] {
        let r = call(
            &t.server,
            "set_reminder",
            json!({"task": "CX-1", "reminder": bad}),
        );
        err_text(&r);
    }
    let r = call(&t.server, "set_reminder", json!({"task": "CX-1"}));
    err_text(&r);

    // schema advertises oneOf
    let tools = common::rpc(&t.server, "tools/list", json!({}));
    let tool = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["name"] == "set_reminder")
        .unwrap()
        .clone();
    assert!(tool["inputSchema"]["properties"]["reminder"]["oneOf"].is_array());
}

#[test]
fn snooze_sets_until() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(
        &t.server,
        "snooze_reminder",
        json!({"task": "CX-1", "until": "2030-06-01T09:30"}),
    );
    let v = ok(&r);
    assert!(v["task"]["snoozed_until"]
        .as_str()
        .unwrap()
        .starts_with("2030-06-01T09:30"));
    let r = call(
        &t.server,
        "snooze_reminder",
        json!({"task": "CX-1", "until": "tomorrow"}),
    );
    err_text(&r);
}

#[test]
fn malformed_ids_name_the_argument_and_value() {
    let t = new_server();
    seed(t.dir.path());
    let cases = [
        (
            "get_note",
            json!({"note": "x"}),
            "argument note must be a UUID (got 'x')",
        ),
        (
            "update_note",
            json!({"note": "x", "title": "t"}),
            "argument note must be a UUID (got 'x')",
        ),
        (
            "set_checklist_item",
            json!({"item": "x", "done": true}),
            "argument item must be a UUID (got 'x')",
        ),
        (
            "set_dependency_resolved",
            json!({"dependency": "x", "resolved": true}),
            "argument dependency must be a UUID (got 'x')",
        ),
        (
            "get_task",
            json!({"task": "x"}),
            "argument task: expected a task id like CX-14 or a UUID (got 'x')",
        ),
        (
            "move_task",
            json!({"task": "CX-1", "phase": "Hecho", "before": "x"}),
            "argument before: expected a task id like CX-14 or a UUID (got 'x')",
        ),
        (
            "add_dependency",
            json!({"task": "CX-1", "on_task": "x"}),
            "argument on_task: expected a task id like CX-14 or a UUID (got 'x')",
        ),
    ];
    for (tool, args, want) in cases {
        assert_eq!(err_text(&call(&t.server, tool, args)), want, "{tool}");
    }
}

#[test]
fn store_open_errors_are_mapped() {
    // A data dir that is a regular file cannot be opened.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("not-a-dir");
    std::fs::write(&file, b"x").unwrap();
    let server = kanstra_mcp::Server::new(file);
    let m = err_text(&call(&server, "list_people", json!({})));
    assert!(m.starts_with("storage error: "), "{m}");
}
