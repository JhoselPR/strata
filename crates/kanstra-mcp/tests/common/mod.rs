#![allow(dead_code)]
use kanstra_mcp::tools::Tool;
use kanstra_mcp::Server;
use serde_json::{json, Value};

pub struct TestServer {
    pub dir: tempfile::TempDir,
    pub server: Server,
}

pub fn new_server() -> TestServer {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::new(dir.path().to_path_buf());
    TestServer { dir, server }
}

pub fn new_server_with(tools: Vec<Tool>) -> TestServer {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::with_tools(dir.path().to_path_buf(), tools);
    TestServer { dir, server }
}

/// Sends one request and returns the parsed response.
pub fn rpc(server: &Server, method: &str, params: Value) -> Value {
    let req = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let line = server.handle_line(&req.to_string()).expect("response expected");
    serde_json::from_str(&line).unwrap()
}
