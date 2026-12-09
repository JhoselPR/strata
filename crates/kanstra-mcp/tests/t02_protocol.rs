mod common;
use common::*;
use kanstra_mcp::tools::{Ctx, Tool, ToolError};
use kanstra_mcp::{resolve_data_dir, Server};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn s(v: &str) -> String {
    v.to_string()
}

#[test]
fn initialize_negotiates_version() {
    let t = new_server();
    let r = rpc(
        &t.server,
        "initialize",
        json!({"protocolVersion": "2025-06-18"}),
    );
    assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(r["result"]["serverInfo"]["name"], "kanstra-mcp");
    assert_eq!(r["result"]["capabilities"]["tools"]["listChanged"], false);
    assert!(r["result"]["instructions"].is_string());
    let r = rpc(
        &t.server,
        "initialize",
        json!({"protocolVersion": "1999-01-01"}),
    );
    assert_eq!(r["result"]["protocolVersion"], "2025-11-25");
}

#[test]
fn notifications_get_no_response() {
    let t = new_server();
    let n = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    assert!(t.server.handle_line(&n.to_string()).is_none());
    let n = json!({"jsonrpc": "2.0", "method": "whatever/else"});
    assert!(t.server.handle_line(&n.to_string()).is_none());
}

#[test]
fn rpc_errors_have_right_codes() {
    let t = new_server();
    let r: Value = serde_json::from_str(&t.server.handle_line("{").unwrap()).unwrap();
    assert_eq!(r["error"]["code"], -32700);
    assert!(r["id"].is_null());
    let r: Value = serde_json::from_str(&t.server.handle_line("[]").unwrap()).unwrap();
    assert_eq!(r["error"]["code"], -32600);
    let r: Value = serde_json::from_str(&t.server.handle_line(r#"{"id":3}"#).unwrap()).unwrap();
    assert_eq!(r["error"]["code"], -32600);
    let r = rpc(&t.server, "x", json!({}));
    assert_eq!(r["error"]["code"], -32601);
    let r = rpc(&t.server, "tools/call", json!({"name": "nope"}));
    assert_eq!(r["error"]["code"], -32602);
    assert_eq!(r["error"]["message"], "Unknown tool: nope");
    let r = rpc(&t.server, "tools/call", json!("str"));
    assert_eq!(r["error"]["code"], -32602);
    // ids are echoed exactly, including strings
    let line = t
        .server
        .handle_line(r#"{"jsonrpc":"2.0","id":"abc","method":"ping"}"#)
        .unwrap();
    let r: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(r["id"], "abc");
    assert_eq!(r["result"], json!({}));
}

fn boom(_: &Ctx, _: &Value) -> Result<Value, ToolError> {
    panic!("boom")
}
fn ok_tool(_: &Ctx, _: &Value) -> Result<Value, ToolError> {
    Ok(json!([1, 2]))
}
fn bad_tool(_: &Ctx, _: &Value) -> Result<Value, ToolError> {
    Err(ToolError::InvalidArgs("nope".into()))
}
fn mk(name: &'static str, run: fn(&Ctx, &Value) -> Result<Value, ToolError>) -> Tool {
    Tool {
        name,
        description: "test tool",
        input_schema: json!({"type": "object"}),
        read_only: true,
        run,
    }
}

#[test]
fn tool_panic_becomes_error_result() {
    let t = new_server_with(vec![
        mk("boom", boom),
        mk("ok", ok_tool),
        mk("bad", bad_tool),
    ]);
    let r = rpc(&t.server, "tools/call", json!({"name": "boom"}));
    assert_eq!(r["result"]["isError"], true);
    assert_eq!(r["result"]["content"][0]["text"], "internal error");
    let r = rpc(
        &t.server,
        "tools/call",
        json!({"name": "ok", "arguments": {}}),
    );
    assert_eq!(r["result"]["isError"], false);
    assert_eq!(r["result"]["structuredContent"], json!({"items": [1, 2]}));
    assert_eq!(r["result"]["content"][0]["text"], r#"{"items":[1,2]}"#);
    let r = rpc(&t.server, "tools/call", json!({"name": "bad"}));
    assert_eq!(r["result"]["isError"], true);
    let r = rpc(&t.server, "tools/list", json!({}));
    assert_eq!(r["result"]["tools"][0]["annotations"]["readOnlyHint"], true);
    assert_eq!(
        r["result"]["tools"][0]["annotations"]["destructiveHint"],
        false
    );
}

#[test]
fn server_keeps_serving_after_errors() {
    let t = new_server();
    for _ in 0..2 {
        let r = rpc(&t.server, "ping", json!({}));
        assert_eq!(r["result"], json!({}));
        let r: Value = serde_json::from_str(&t.server.handle_line("not json").unwrap()).unwrap();
        assert_eq!(r["error"]["code"], -32700);
    }
}

#[test]
fn data_dir_resolution_order() {
    let a = vec![s("--data-dir"), s("/a")];
    assert_eq!(
        resolve_data_dir(&a, Some(s("/e")), Some(s("/h"))).unwrap(),
        std::path::PathBuf::from("/a")
    );
    assert_eq!(
        resolve_data_dir(&[], Some(s("/e")), Some(s("/h"))).unwrap(),
        std::path::PathBuf::from("/e")
    );
    assert_eq!(
        resolve_data_dir(&[], None, Some(s("/h"))).unwrap(),
        std::path::PathBuf::from("/h/Library/Application Support/Kanstra")
    );
    assert!(resolve_data_dir(&[], None, None).is_err());
    assert!(resolve_data_dir(&[s("--data-dir")], None, None).is_err());
}

#[test]
fn stdout_only_carries_json_lines() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_kanstra-mcp"))
        .arg("--data-dir")
        .arg(dir.path().join("data"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        let msgs = [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":"two","method":"tools/list"}),
            json!({"jsonrpc":"2.0","id":3,"method":"ping"}),
        ];
        for m in msgs {
            writeln!(stdin, "{m}").unwrap();
        }
    }
    let out = BufReader::new(child.stdout.take().unwrap());
    let lines: Vec<Value> = out
        .lines()
        .map(|l| serde_json::from_str(&l.unwrap()).expect("stdout line is JSON"))
        .collect();
    assert!(child.wait().unwrap().success());
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["id"], 1);
    assert_eq!(lines[1]["id"], "two");
    assert_eq!(lines[2]["id"], 3);
    let _ = Server::new(dir.path().to_path_buf());
}

#[test]
fn data_dir_flag_forms_and_unknown_arguments() {
    let p = |a: &[&str]| {
        let a: Vec<String> = a.iter().map(|x| s(x)).collect();
        resolve_data_dir(&a, Some(s("/e")), Some(s("/h")))
    };
    assert_eq!(
        p(&["--data-dir=/b"]).unwrap(),
        std::path::PathBuf::from("/b")
    );
    assert_eq!(
        p(&["--data-dir", "/c"]).unwrap(),
        std::path::PathBuf::from("/c")
    );
    assert!(p(&["--data-dir="]).is_err());
    let e = p(&["--verbose"]).unwrap_err();
    assert!(e.contains("unknown argument: --verbose"), "{e}");
    let e = p(&["--data-dir", "/c", "extra"]).unwrap_err();
    assert!(e.contains("unknown argument: extra"), "{e}");
}

#[test]
fn binary_rejects_unknown_arguments_and_logs_its_data_dir() {
    let out = Command::new(env!("CARGO_BIN_EXE_kanstra-mcp"))
        .arg("--bogus")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("unknown argument: --bogus"), "{err}");

    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let out = Command::new(env!("CARGO_BIN_EXE_kanstra-mcp"))
        .arg(format!("--data-dir={}", data.display()))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.contains(&data.display().to_string()), "{err}");
    assert!(data.is_dir());
}
