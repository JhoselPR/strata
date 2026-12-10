//! Maps core errors to messages an agent can act on.

use super::ToolError;
use strata_core::{Error, Id, RequiredField, Store, Violation};

fn singular(kind: &str) -> String {
    match kind {
        "people" => "person".into(),
        "dependencies" => "dependency".into(),
        "checklist_items" => "checklist item".into(),
        k => k.strip_suffix('s').unwrap_or(k).replace('_', " "),
    }
}

fn field_name(f: RequiredField) -> &'static str {
    match f {
        RequiredField::Assignee => "assignee",
        RequiredField::StartDate => "start date",
        RequiredField::DueDate => "due date",
    }
}

fn has_dependents(ids: &[String]) -> String {
    format!(
        "other open tasks depend on this one ({}); retry with force: true to archive anyway",
        ids.join(", ")
    )
}

/// One line per broken phase rule, without the retry hint.
pub fn violations_text(vs: &[Violation]) -> String {
    vs.iter()
        .map(|v| match v {
            Violation::OnlyFrom { allowed } => {
                format!("phase only accepts tasks from: {}", allowed.join(", "))
            }
            Violation::WipLimit { limit } => format!("phase is at its WIP limit ({limit})"),
            Violation::MissingField(f) => format!("required field missing: {}", field_name(*f)),
            Violation::PendingDependencies(n) => format!("task has {n} pending dependencies"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Error text when an item was created but a follow-up write failed: it names
/// the item so the agent does not retry into a duplicate. `item` is e.g.
/// `"task CX-8"`, `step` what failed, `fix` how to finish the job.
pub fn created_but_failed(item: &str, step: &str, cause: &str, fix: &str) -> String {
    format!("the {item} was created but {step}: {cause}. Do not create it again; {fix}.")
}

fn map(e: Error, dependents: impl FnOnce(&[Id]) -> String) -> ToolError {
    let msg = match e {
        Error::NotFound { kind, id } => format!("{} not found: {id}", singular(kind)),
        Error::Archived => {
            "this project is archived (read-only); the user must restore it in the app".into()
        }
        Error::RuleViolation(vs) => format!(
            "{}\nRetry with force: true to move anyway; the override is recorded in the history.",
            violations_text(&vs)
        ),
        Error::DependencyCycle => "that dependency would create a cycle".into(),
        Error::HasDependents(ids) => dependents(&ids),
        Error::Validation(m) => m.english(),
        Error::InUse => "data is being restored; try again in a moment".into(),
        Error::InvalidKey(m) => format!("invalid key: {m}"),
        Error::DuplicateKey(m) => format!("duplicate key: {m}"),
        Error::CollectionNotEmpty => "collection is not empty".into(),
        Error::NotArchived => "this item is not archived".into(),
        Error::UndoConflict => "undo conflict".into(),
        Error::UnsupportedFormat(v) => format!("unsupported format version: {v}"),
        Error::Db(e) => format!("storage error: {e}"),
        Error::Io(e) => format!("storage error: {e}"),
        Error::Json(e) => format!("storage error: {e}"),
        Error::Zip(m) => format!("storage error: {m}"),
    };
    ToolError::Failed(msg)
}

/// Renders `HasDependents` with raw UUIDs; use `from_core_in` when a store is at hand.
pub fn from_core(e: Error) -> ToolError {
    map(e, |ids| {
        has_dependents(&ids.iter().map(|i| i.to_string()).collect::<Vec<_>>())
    })
}

/// Like `from_core`, but renders `HasDependents` with display ids (UUID fallback).
pub fn from_core_in(store: &Store, e: Error) -> ToolError {
    map(e, |ids| {
        let names: Vec<String> = ids
            .iter()
            .map(|id| {
                store
                    .task(*id)
                    .and_then(|t| store.display_id(&t))
                    .unwrap_or_else(|_| id.to_string())
            })
            .collect();
        has_dependents(&names)
    })
}
