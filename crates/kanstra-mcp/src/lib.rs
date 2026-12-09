//! Kanstra MCP server: JSON-RPC 2.0 over stdio, one JSON message per line.

pub mod rpc;
pub mod server;
pub mod tools;

pub use server::{resolve_data_dir, Server};
