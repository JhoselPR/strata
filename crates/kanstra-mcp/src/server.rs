use crate::rpc::{self, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, PARSE_ERROR};
use crate::tools::{all_tools, Ctx, Tool, ToolError};
use serde_json::{json, Map, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

const SUPPORTED_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Kanstra is a personal task manager. Tasks are identified by their visible ID (e.g. CX-14, case-insensitive) or UUID, and projects by their key (e.g. CX) or UUID; every change you make is recorded in the history as made \"via MCP\".";

pub struct Server {
    data_dir: PathBuf,
    tools: Vec<Tool>,
}

impl Server {
    pub fn new(data_dir: PathBuf) -> Server {
        Server::with_tools(data_dir, all_tools())
    }

    pub fn with_tools(data_dir: PathBuf, tools: Vec<Tool>) -> Server {
        Server { data_dir, tools }
    }

    /// Handles one line; `None` for notifications.
    pub fn handle_line(&self, line: &str) -> Option<String> {
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                return Some(rpc::error(
                    &Value::Null,
                    PARSE_ERROR,
                    &format!("Parse error: {e}"),
                ))
            }
        };
        let Some(obj) = msg.as_object() else {
            return Some(rpc::error(&Value::Null, INVALID_REQUEST, "Invalid request"));
        };
        let Some(method) = obj.get("method").and_then(Value::as_str) else {
            let id = obj.get("id").cloned().unwrap_or(Value::Null);
            return Some(rpc::error(
                &id,
                INVALID_REQUEST,
                "Invalid request: missing method",
            ));
        };
        let Some(id) = obj.get("id") else {
            return None; // notification
        };
        let params = obj.get("params").cloned().unwrap_or_else(|| json!({}));
        if !params.is_object() {
            return Some(rpc::error(id, INVALID_PARAMS, "params must be an object"));
        }
        Some(match self.dispatch(method, &params) {
            Ok(result) => rpc::success(id, result),
            Err((code, message)) => rpc::error(id, code, &message),
        })
    }

    fn dispatch(&self, method: &str, params: &Value) -> Result<Value, (i64, String)> {
        match method {
            "initialize" => {
                let requested = params.get("protocolVersion").and_then(Value::as_str);
                let version = SUPPORTED_VERSIONS
                    .iter()
                    .find(|v| Some(**v) == requested)
                    .unwrap_or(&SUPPORTED_VERSIONS[0]);
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "kanstra-mcp", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": INSTRUCTIONS,
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => {
                let tools: Vec<Value> = self
                    .tools
                    .iter()
                    .map(|t| {
                        json!({
                            "name": t.name,
                            "description": t.description,
                            "inputSchema": t.input_schema,
                            "annotations": {"readOnlyHint": t.read_only, "destructiveHint": false},
                        })
                    })
                    .collect();
                Ok(json!({"tools": tools}))
            }
            "tools/call" => self.call_tool(params),
            _ => Err((METHOD_NOT_FOUND, format!("Method not found: {method}"))),
        }
    }

    fn call_tool(&self, params: &Value) -> Result<Value, (i64, String)> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or((INVALID_PARAMS, "Missing tool name".to_string()))?;
        let args = match params.get("arguments") {
            None | Some(Value::Null) => Value::Object(Map::new()),
            Some(v) if v.is_object() => v.clone(),
            Some(_) => return Err((INVALID_PARAMS, "arguments must be an object".to_string())),
        };
        let tool = self
            .tools
            .iter()
            .find(|t| t.name == name)
            .ok_or_else(|| (INVALID_PARAMS, format!("Unknown tool: {name}")))?;
        if let Some(e) = unknown_argument(tool, &args) {
            return Ok(error_result(e.message()));
        }
        let ctx = Ctx::new(self.data_dir.clone());
        let outcome = catch_unwind(AssertUnwindSafe(|| (tool.run)(&ctx, &args)));
        Ok(match outcome {
            Ok(Ok(value)) => {
                let structured = if value.is_object() {
                    value
                } else {
                    json!({"items": value})
                };
                json!({
                    "content": [{"type": "text", "text": structured.to_string()}],
                    "structuredContent": structured,
                    "isError": false,
                })
            }
            Ok(Err(e)) => error_result(e.message()),
            Err(_) => error_result("internal error"),
        })
    }
}

/// Rejects argument keys the tool's schema does not declare, so a misspelled
/// field is reported instead of silently ignored.
fn unknown_argument(tool: &Tool, args: &Value) -> Option<ToolError> {
    let props = tool.input_schema.get("properties")?.as_object()?;
    let given = args.as_object()?;
    let bad = given.keys().find(|k| !props.contains_key(*k))?;
    let expected: Vec<&str> = props.keys().map(String::as_str).collect();
    Some(ToolError::InvalidArgs(format!(
        "unknown argument: {bad} (expected: {})",
        expected.join(", ")
    )))
}

fn error_result(msg: &str) -> Value {
    json!({"content": [{"type": "text", "text": msg}], "isError": true})
}

/// `--data-dir <path>` (or `--data-dir=<path>`) > `KANSTRA_DATA_DIR` >
/// `$HOME/Library/Application Support/Kanstra`. Any other argument is an error.
pub fn resolve_data_dir(
    args: &[String],
    env: Option<String>,
    home: Option<String>,
) -> Result<PathBuf, String> {
    let mut flag: Option<String> = None;
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        let value = if a == "--data-dir" {
            rest.next().cloned().unwrap_or_default()
        } else if let Some(v) = a.strip_prefix("--data-dir=") {
            v.to_owned()
        } else {
            return Err(format!(
                "unknown argument: {a} (usage: kanstra-mcp [--data-dir <path>])"
            ));
        };
        if value.is_empty() {
            return Err("--data-dir requires a path".to_string());
        }
        flag = Some(value);
    }
    if let Some(p) = flag {
        return Ok(PathBuf::from(p));
    }
    if let Some(e) = env.filter(|e| !e.is_empty()) {
        return Ok(PathBuf::from(e));
    }
    match home.filter(|h| !h.is_empty()) {
        Some(h) => Ok(PathBuf::from(h).join("Library/Application Support/Kanstra")),
        None => Err(
            "cannot determine data dir: pass --data-dir, or set KANSTRA_DATA_DIR or HOME"
                .to_string(),
        ),
    }
}
