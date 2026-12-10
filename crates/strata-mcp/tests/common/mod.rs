#![allow(dead_code)]
use strata_mcp::tools::Tool;
use strata_mcp::Server;
use serde_json::{json, Value};

pub struct TestServer {
    pub dir: tempfile::TempDir,
    pub server: Server,
}

pub fn new_server() -> TestServer {
    let dir = tempfile::tempdir().unwrap();
    spanish(dir.path());
    let server = Server::new(dir.path().to_path_buf());
    TestServer { dir, server }
}

pub fn new_server_with(tools: Vec<Tool>) -> TestServer {
    let dir = tempfile::tempdir().unwrap();
    spanish(dir.path());
    let server = Server::with_tools(dir.path().to_path_buf(), tools);
    TestServer { dir, server }
}

/// These tests name phases in Spanish: store that locale before the server opens.
fn spanish(dir: &std::path::Path) {
    drop(strata_core::Store::open_with_locale(dir, strata_core::Origin::User, Some(strata_core::Locale::Es)).unwrap());
}

/// Sends one request and returns the parsed response.
pub fn rpc(server: &Server, method: &str, params: Value) -> Value {
    let req = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let line = server
        .handle_line(&req.to_string())
        .expect("response expected");
    serde_json::from_str(&line).unwrap()
}

/// Ids of the data created by `seed`.
pub struct Seed {
    pub collection: strata_core::Id,
    pub project: strata_core::Id,
    pub phases: Vec<strata_core::Phase>,
    pub label: strata_core::Id,
    pub person: strata_core::Id,
    /// CX-1 (High, label "bug", assignee Ana), CX-2, GEN-1.
    pub cx1: strata_core::Task,
    pub cx2: strata_core::Task,
    pub gen1: strata_core::Task,
}

/// Seeds `dir` through a `Store` opened as `Origin::User`, then closes it.
/// Project CX "Cortex" has phases "Por hacer", "En curso", "Hecho", "Revisión",
/// "Entrega"; label "bug" and person "Ana" exist.
pub fn seed(dir: &std::path::Path) -> Seed {
    use strata_core::{NewCollection, NewProject, NewTask, Origin, Priority, Scope, Store};
    let mut s = Store::open_with_locale(dir, Origin::User, Some(strata_core::Locale::Es)).unwrap();
    let c = s
        .create_collection(NewCollection {
            name: "Work".into(),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap();
    let p = s
        .create_project(NewProject {
            collection_id: c.id,
            name: "Cortex".into(),
            key: "CX".into(),
            symbol: "rocket".into(),
        })
        .unwrap();
    let scope = Scope::Project(p.id);
    s.create_phase(scope, "Revisión", "#F59E0B").unwrap();
    s.create_phase(scope, "Entrega", "#8B5CF6").unwrap();
    let label = s.create_label(scope, "bug", "#EF4444").unwrap();
    let person = s.create_person("Ana", "#10B981").unwrap();
    let cx1 = s
        .create_task(NewTask {
            scope,
            title: "Fix webhook".into(),
            priority: Priority::High,
            label_ids: vec![label.id],
            assignee_id: Some(person.id),
            ..Default::default()
        })
        .unwrap();
    let cx2 = s
        .create_task(NewTask {
            scope,
            title: "Second".into(),
            ..Default::default()
        })
        .unwrap();
    let gen1 = s
        .create_task(NewTask {
            title: "Loose".into(),
            ..Default::default()
        })
        .unwrap();
    let phases = s.phases(scope).unwrap();
    Seed {
        collection: c.id,
        project: p.id,
        phases,
        label: label.id,
        person: person.id,
        cx1,
        cx2,
        gen1,
    }
}

/// Calls a tool through `tools/call` and returns the result object
/// (`content`, `structuredContent`, `isError`).
pub fn call(server: &Server, tool: &str, args: Value) -> Value {
    let resp = rpc(
        server,
        "tools/call",
        json!({"name": tool, "arguments": args}),
    );
    resp.get("result")
        .unwrap_or_else(|| panic!("no result for {tool}: {resp}"))
        .clone()
}
