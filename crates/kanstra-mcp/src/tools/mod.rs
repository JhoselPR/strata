//! Tool registry.

pub mod args;
pub mod details;
pub mod errors;
pub mod notes;
pub mod read;
pub mod tasks;
pub mod view;

use chrono::{Local, NaiveDate, NaiveDateTime};
use kanstra_core::{Origin, Store};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug)]
pub enum ToolError {
    InvalidArgs(String),
    Failed(String),
}

impl ToolError {
    pub fn message(&self) -> &str {
        match self {
            ToolError::InvalidArgs(m) | ToolError::Failed(m) => m,
        }
    }
}

pub struct Ctx {
    pub data_dir: PathBuf,
    pub today: NaiveDate,
    pub now: NaiveDateTime,
}

impl Ctx {
    pub fn new(data_dir: PathBuf) -> Ctx {
        let now = Local::now().naive_local();
        Ctx {
            data_dir,
            today: now.date(),
            now,
        }
    }

    pub fn store(&self) -> Result<Store, ToolError> {
        Store::open(&self.data_dir, Origin::Mcp).map_err(|e| ToolError::Failed(format!("{e}")))
    }
}

pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
    pub read_only: bool,
    pub run: fn(&Ctx, &Value) -> Result<Value, ToolError>,
}

/// Every tool the server exposes. Later tasks add one line per module, e.g.
/// `all.extend(read::tools());`.
pub fn all_tools() -> Vec<Tool> {
    let mut all: Vec<Tool> = Vec::new();
    all.extend(read::tools());
    all.extend(tasks::tools());
    all.extend(details::tools());
    all.extend(notes::tools());
    all
}
