mod common;
use common::*;
use kanstra_core::{Origin, PhaseRules, Store};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

fn ok(r: &Value) -> &Value {
    assert_eq!(r["isError"], false, "unexpected error: {r}");
    &r["structuredContent"]
}

fn err_text(r: &Value) -> String {
    assert_eq!(r["isError"], true, "expected error: {r}");
    r["content"][0]["text"].as_str().unwrap().to_owned()
}

fn spawn(data: &std::path::Path) -> (Child, ChildStdin, BufReader<ChildStdout>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kanstra-mcp"))
        .arg("--data-dir")
        .arg(data)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdin = child.stdin.take().unwrap();
    let stdout = BufReader::new(child.stdout.take().unwrap());
    (child, stdin, stdout)
}

fn send(stdin: &mut ChildStdin, out: &mut BufReader<ChildStdout>, msg: Value) -> Value {
    writeln!(stdin, "{msg}").unwrap();
    stdin.flush().unwrap();
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    serde_json::from_str(&line).expect("stdout line is JSON")
}

#[test]
fn notes_create_update_and_search() {
    let t = new_server();
    seed(t.dir.path());
    let r = call(
        &t.server,
        "create_note",
        json!({"scope": "CX", "title": "Kickoff", "body": "Agenda: zebrafish"}),
    );
    let n = ok(&r).clone();
    assert_eq!(n["title"], "Kickoff");
    assert_eq!(n["body"], "Agenda: zebrafish");
    assert_eq!(n["scope"], "CX");
    let id = n["id"].as_str().unwrap().to_owned();

    // Without a body the note is empty.
    let r = call(
        &t.server,
        "create_note",
        json!({"scope": "general", "title": "Empty"}),
    );
    assert_eq!(ok(&r)["body"], "");

    let r = call(
        &t.server,
        "update_note",
        json!({"note": id, "title": "Kickoff 2"}),
    );
    assert_eq!(ok(&r)["title"], "Kickoff 2");
    assert_eq!(ok(&r)["body"], "Agenda: zebrafish");
    let r = call(
        &t.server,
        "update_note",
        json!({"note": id, "body": "New body"}),
    );
    assert_eq!(ok(&r)["body"], "New body");
    assert_eq!(ok(&r)["title"], "Kickoff 2");

    let r = call(&t.server, "search", json!({"query": "Kickoff"}));
    let items = ok(&r)["items"].as_array().unwrap();
    assert!(items
        .iter()
        .any(|i| i["kind"] == "note" && i["id"] == id.as_str()));

    // Errors.
    assert!(
        err_text(&call(&t.server, "update_note", json!({"note": id}))).contains("at least one")
    );
    assert!(
        call(
            &t.server,
            "update_note",
            json!({"note": "nope", "title": "x"})
        )["isError"]
            == true
    );
    let r = call(
        &t.server,
        "create_note",
        json!({"scope": "CX", "title": "  "}),
    );
    assert!(!err_text(&r).is_empty());
    let r = call(
        &t.server,
        "update_note",
        json!({"note": kanstra_core::Id::new().to_string(), "title": "x"}),
    );
    assert!(err_text(&r).contains("not found"));
}

#[test]
fn archived_project_refuses_note_writes() {
    let t = new_server();
    let s = seed(t.dir.path());
    let r = call(
        &t.server,
        "create_note",
        json!({"scope": "CX", "title": "A"}),
    );
    let id = ok(&r)["id"].as_str().unwrap().to_owned();
    Store::open(t.dir.path(), Origin::User)
        .unwrap()
        .archive_project(s.project)
        .unwrap();
    let r = call(
        &t.server,
        "create_note",
        json!({"scope": "CX", "title": "B"}),
    );
    assert!(err_text(&r).contains("archived"));
    let r = call(&t.server, "update_note", json!({"note": id, "title": "C"}));
    assert!(err_text(&r).contains("archived"));
}

#[test]
fn create_note_names_the_note_when_the_body_write_fails() {
    // Force the second write to fail by archiving between the two core calls is
    // not possible from outside, so check the message builder directly.
    let msg = kanstra_mcp::tools::notes::body_failure_message("abc", "storage error: x");
    assert!(msg.contains("abc"), "{msg}");
    assert!(msg.contains("Do not create it again"), "{msg}");
}

#[test]
fn forbidden_capabilities_are_absent() {
    let t = new_server();
    let r = rpc(&t.server, "tools/list", json!({}));
    let names: Vec<&str> = r["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(!names.is_empty());
    for bad in [
        "delete",
        "remove",
        "phase_rules",
        "theme",
        "restore_backup",
        "import",
        "create_project",
        "archive_project",
    ] {
        for n in &names {
            assert!(!n.contains(bad), "tool {n} contains {bad}");
        }
    }
    let r = rpc(
        &t.server,
        "tools/call",
        json!({"name": "delete_task", "arguments": {"task": "CX-1"}}),
    );
    assert_eq!(r["error"]["code"], -32602);
}

#[test]
fn every_tool_has_object_schema_and_description() {
    let t = new_server();
    let r = rpc(&t.server, "tools/list", json!({}));
    for tool in r["result"]["tools"].as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        assert_eq!(tool["inputSchema"]["type"], "object", "{name}");
        assert!(
            !tool["description"].as_str().unwrap_or("").is_empty(),
            "{name} lacks a description"
        );
    }
}

#[test]
fn idle_server_does_not_block_restore() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let (mut child, mut stdin, mut out) = spawn(&data);
    let r = send(
        &mut stdin,
        &mut out,
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
    );
    assert_eq!(r["id"], 1);
    let r = send(
        &mut stdin,
        &mut out,
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
               "params":{"name":"create_task","arguments":{"title":"Written"}}}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");

    // The server is running and idle: back up, then restore.
    let backups = dir.path().join("backups");
    let backup = {
        let mut s = Store::open(&data, Origin::User).unwrap();
        s.run_backup_if_due(&backups, chrono::Local::now().date_naive())
            .unwrap()
            .expect("backup created")
    };
    Store::restore_backup(&backup, &data).expect("idle server must not hold the data open");

    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn full_session_over_stdio() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    {
        let s = seed(&data);
        let rev = s.phases.iter().find(|p| p.name == "Revisión").unwrap().id;
        let ent = s.phases.iter().find(|p| p.name == "Entrega").unwrap().id;
        let mut u = Store::open(&data, Origin::User).unwrap();
        u.set_phase_rules(
            ent,
            PhaseRules {
                only_from: vec![rev],
                ..Default::default()
            },
        )
        .unwrap();
    }
    let (mut child, mut stdin, mut out) = spawn(&data);
    let r = send(
        &mut stdin,
        &mut out,
        json!({"jsonrpc":"2.0","id":"init","method":"initialize","params":{"protocolVersion":"2025-11-25"}}),
    );
    assert_eq!(r["id"], "init");
    assert_eq!(r["result"]["serverInfo"]["name"], "kanstra-mcp");
    let r = send(
        &mut stdin,
        &mut out,
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
    );
    assert_eq!(r["id"], 2);
    assert!(r["result"]["tools"].as_array().unwrap().len() > 10);

    let call = |stdin: &mut ChildStdin,
                out: &mut BufReader<ChildStdout>,
                id: i64,
                name: &str,
                args: Value| {
        let r = send(
            stdin,
            out,
            json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":args}}),
        );
        assert_eq!(r["id"], id);
        r["result"].clone()
    };
    let r = call(
        &mut stdin,
        &mut out,
        3,
        "create_task",
        json!({"scope": "CX", "title": "E2E"}),
    );
    let tid = ok(&r)["display_id"].as_str().unwrap().to_owned();
    let r = call(
        &mut stdin,
        &mut out,
        4,
        "move_task",
        json!({"task": tid, "phase": "Entrega"}),
    );
    assert!(err_text(&r).contains("only accepts tasks from"));
    let r = call(
        &mut stdin,
        &mut out,
        5,
        "move_task",
        json!({"task": tid, "phase": "Entrega", "force": true}),
    );
    assert_eq!(ok(&r)["phase"], "Entrega");
    let r = call(&mut stdin, &mut out, 6, "get_task", json!({"task": tid}));
    assert_eq!(ok(&r)["task"]["phase"], "Entrega");
    drop(stdin);
    assert!(child.wait().unwrap().success());

    let u = Store::open(&data, Origin::User).unwrap();
    let t = u.task_by_display_id(&tid).unwrap();
    let h = u.history(t.id).unwrap();
    assert!(
        h.iter()
            .any(|e| e.field == "rule_override" && e.origin == Origin::Mcp),
        "{h:?}"
    );
    assert!(h.iter().all(|e| e.origin == Origin::Mcp), "{h:?}");
}

#[test]
fn invalid_utf8_line_is_a_parse_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut child, mut stdin, mut out) = spawn(&dir.path().join("data"));
    stdin.write_all(&[0xff, 0xfe, b'\n']).unwrap();
    writeln!(stdin, "{}", json!({"jsonrpc":"2.0","id":7,"method":"ping"})).unwrap();
    drop(stdin);
    let mut l1 = String::new();
    out.read_line(&mut l1).unwrap();
    let r1: Value = serde_json::from_str(&l1).unwrap();
    assert_eq!(r1["error"]["code"], -32700);
    assert_eq!(r1["id"], Value::Null);
    let mut l2 = String::new();
    out.read_line(&mut l2).unwrap();
    let r2: Value = serde_json::from_str(&l2).unwrap();
    assert_eq!(r2["id"], 7);
    assert!(r2.get("result").is_some());
    assert!(child.wait().unwrap().success());
}

#[test]
fn readme_names_every_tool() {
    let readme = include_str!("../README.md");
    for tool in kanstra_mcp::tools::all_tools() {
        assert!(
            readme.contains(&format!("`{}`", tool.name)),
            "README does not mention tool {}",
            tool.name
        );
    }
}
