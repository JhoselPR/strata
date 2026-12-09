//! Tools that create and edit notes. There is no tool to delete notes.

use super::args::*;
use super::errors::{created_but_failed, from_core_in};
use super::view::*;
use super::{Ctx, Tool, ToolError};
use kanstra_core::{Id, NotePatch};
use serde_json::{json, Value};

const SCOPE_HELP: &str = "\"general\" or a project key such as CX (any case) or its UUID.";

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn to_json<T: serde::Serialize>(v: T) -> Result<Value, ToolError> {
    serde_json::to_value(v).map_err(|e| ToolError::Failed(format!("internal error: {e}")))
}

/// Error text when the note was created but writing its body failed: it names
/// the note so the agent does not retry into a duplicate.
pub fn body_failure_message(note_id: &str, cause: &str) -> String {
    created_but_failed(
        &format!("note {note_id}"),
        "its body could not be saved",
        cause,
        &format!("use update_note with note {note_id} to set the body"),
    )
}

fn create_note(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let scope = req_str(args, "scope")?;
    let title = req_str(args, "title")?;
    let body = opt_str(args, "body")?;
    let mut store = ctx.store()?;
    let scope = resolve_scope(&store, scope)?;
    let mut note = store
        .create_note(scope, title)
        .map_err(|e| from_core_in(&store, e))?;
    if let Some(body) = body {
        note = store
            .update_note(
                note.id,
                NotePatch {
                    title: None,
                    body_md: Some(body.to_owned()),
                },
            )
            .map_err(|e| {
                let cause = from_core_in(&store, e);
                ToolError::Failed(body_failure_message(&note.id.to_string(), cause.message()))
            })?;
    }
    to_json(note_view(&store, &note)?)
}

fn update_note(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = req_str(args, "note")?
        .trim()
        .parse::<Id>()
        .map_err(|_| ToolError::InvalidArgs("argument note must be a UUID".into()))?;
    let title = opt_str(args, "title")?;
    let body = opt_str(args, "body")?;
    if title.is_none() && body.is_none() {
        return Err(ToolError::InvalidArgs(
            "pass at least one of title or body".into(),
        ));
    }
    let mut store = ctx.store()?;
    let note = store
        .update_note(
            id,
            NotePatch {
                title: title.map(str::to_owned),
                body_md: body.map(str::to_owned),
            },
        )
        .map_err(|e| from_core_in(&store, e))?;
    to_json(note_view(&store, &note)?)
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "create_note",
            description: "Creates a note in General or in a project and returns it. With body, the note is created and then its Markdown body is written (two separate changes). Notes cannot be deleted.",
            input_schema: schema(
                json!({
                    "scope": {"type": "string", "description": SCOPE_HELP},
                    "title": {"type": "string", "description": "Note title."},
                    "body": {"type": "string", "description": "Markdown body."},
                }),
                &["scope", "title"],
            ),
            read_only: false,
            run: create_note,
        },
        Tool {
            name: "update_note",
            description: "Changes a note's title and/or Markdown body and returns it. Pass at least one of title or body; body replaces the whole text.",
            input_schema: schema(
                json!({
                    "note": {"type": "string", "description": "Note UUID."},
                    "title": {"type": "string", "description": "New title."},
                    "body": {"type": "string", "description": "New Markdown body (replaces the old one)."},
                }),
                &["note"],
            ),
            read_only: false,
            run: update_note,
        },
    ]
}
