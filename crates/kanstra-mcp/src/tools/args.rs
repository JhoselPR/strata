//! Argument parsing and identifier resolution shared by all tools.

use super::errors::from_core;
use super::ToolError;
use chrono::{NaiveDate, NaiveDateTime};
use kanstra_core::text::normalize;
use kanstra_core::{Error, Id, Project, Scope, Store, Task};
use serde_json::Value;

fn bad(msg: String) -> ToolError {
    ToolError::InvalidArgs(msg)
}

fn get<'a>(args: &'a Value, key: &str) -> Option<&'a Value> {
    args.get(key).filter(|v| !v.is_null())
}

pub fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, ToolError> {
    match get(args, key) {
        None => Err(bad(format!("missing required argument: {key}"))),
        Some(Value::String(s)) => Ok(s),
        Some(_) => Err(bad(format!("argument {key} must be a string"))),
    }
}

pub fn opt_str<'a>(args: &'a Value, key: &str) -> Result<Option<&'a str>, ToolError> {
    match get(args, key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(bad(format!("argument {key} must be a string"))),
    }
}

pub fn opt_bool(args: &Value, key: &str) -> Result<Option<bool>, ToolError> {
    match get(args, key) {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(bad(format!("argument {key} must be a boolean"))),
    }
}

pub fn opt_u32(args: &Value, key: &str) -> Result<Option<u32>, ToolError> {
    match get(args, key) {
        None => Ok(None),
        Some(v) => v
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| bad(format!("argument {key} must be a non-negative integer"))),
    }
}

/// An optional count from 0 to `max`, `default` when absent.
pub fn opt_count(args: &Value, key: &str, default: u32, max: u32) -> Result<u32, ToolError> {
    match get(args, key) {
        None => Ok(default),
        Some(v) => v
            .as_u64()
            .filter(|n| *n <= u64::from(max))
            .map(|n| n as u32)
            .ok_or_else(|| bad(format!("argument {key} must be an integer from 0 to {max}"))),
    }
}

/// An optional array of strings.
pub fn opt_str_list(args: &Value, key: &str) -> Result<Option<Vec<String>>, ToolError> {
    match get(args, key) {
        None => Ok(None),
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| v.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .map(Some)
            .ok_or_else(|| bad(format!("argument {key} must be an array of strings"))),
        Some(_) => Err(bad(format!("argument {key} must be an array of strings"))),
    }
}

/// `YYYY-MM-DD`.
pub fn date(args: &Value, key: &str) -> Result<Option<NaiveDate>, ToolError> {
    opt_str(args, key)?
        .map(|s| {
            NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").map_err(|_| {
                bad(format!(
                    "argument {key} must be a date like YYYY-MM-DD, got '{s}'"
                ))
            })
        })
        .transpose()
}

/// `YYYY-MM-DDTHH:MM` (local time).
pub fn datetime(args: &Value, key: &str) -> Result<Option<NaiveDateTime>, ToolError> {
    opt_str(args, key)?
        .map(|s| {
            NaiveDateTime::parse_from_str(s.trim(), "%Y-%m-%dT%H:%M").map_err(|_| {
                bad(format!(
                    "argument {key} must be a date and time like YYYY-MM-DDTHH:MM, got '{s}'"
                ))
            })
        })
        .transpose()
}

fn not_found(kind: &'static str, id: &str) -> ToolError {
    from_core(Error::NotFound {
        kind,
        id: id.to_owned(),
    })
}

fn looks_like_display_id(s: &str) -> bool {
    match s.rsplit_once('-') {
        Some((key, n)) => {
            (2..=4).contains(&key.len())
                && key.chars().all(|c| c.is_ascii_alphabetic())
                && !n.is_empty()
                && n.chars().all(|c| c.is_ascii_digit())
        }
        None => false,
    }
}

/// A required argument that must be a UUID (notes, checklist items, dependencies).
pub fn uuid_arg(args: &Value, key: &str) -> Result<Id, ToolError> {
    let v = req_str(args, key)?.trim();
    v.parse::<Id>()
        .map_err(|_| bad(format!("argument {key} must be a UUID (got '{v}')")))
}

/// A UUID, or a display id like `CX-14` (any case). `arg` is the argument's
/// name, used in the error when `s` is neither.
pub fn resolve_task(store: &Store, arg: &str, s: &str) -> Result<Task, ToolError> {
    let s = s.trim();
    if let Ok(id) = s.parse::<Id>() {
        return store.task(id).map_err(from_core);
    }
    if !looks_like_display_id(s) {
        return Err(bad(format!(
            "argument {arg}: expected a task id like CX-14 or a UUID (got '{s}')"
        )));
    }
    store.task_by_display_id(s).map_err(from_core)
}

/// A project key (any case) or UUID; archived projects included.
pub fn resolve_project(store: &Store, s: &str) -> Result<Project, ToolError> {
    let s = s.trim();
    if let Ok(id) = s.parse::<Id>() {
        return store.project(id).map_err(from_core);
    }
    store
        .list_projects(true)
        .map_err(from_core)?
        .into_iter()
        .find(|p| p.key.eq_ignore_ascii_case(s))
        .ok_or_else(|| not_found("projects", s))
}

/// `"general"` or its key `"GEN"` (any case), or a project.
pub fn resolve_scope(store: &Store, s: &str) -> Result<Scope, ToolError> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("general") || t.eq_ignore_ascii_case("gen") {
        return Ok(Scope::General);
    }
    match resolve_project(store, t) {
        Ok(p) => Ok(Scope::Project(p.id)),
        Err(ToolError::Failed(m)) => Err(ToolError::Failed(format!(
            "{m} (a scope is \"general\" or a project key)"
        ))),
        Err(e) => Err(e),
    }
}

fn join<'a>(names: impl Iterator<Item = &'a String>) -> String {
    let v: Vec<&str> = names.map(String::as_str).collect();
    if v.is_empty() {
        "(none)".into()
    } else {
        v.join(", ")
    }
}

/// Exact name (accent/case-insensitive), else a unique prefix.
pub fn resolve_phase(store: &Store, scope: Scope, name: &str) -> Result<Id, ToolError> {
    let phases = store.phases(scope).map_err(from_core)?;
    let want = normalize(name);
    if let Some(p) = phases.iter().find(|p| normalize(&p.name) == want) {
        return Ok(p.id);
    }
    let matches: Vec<_> = phases
        .iter()
        .filter(|p| !want.is_empty() && normalize(&p.name).starts_with(&want))
        .collect();
    match matches.as_slice() {
        [p] => Ok(p.id),
        [] => Err(bad(format!(
            "unknown phase '{name}'; available phases: {}",
            join(phases.iter().map(|p| &p.name))
        ))),
        _ => Err(bad(format!(
            "ambiguous phase '{name}'; it matches: {}",
            join(matches.iter().map(|p| &p.name))
        ))),
    }
}

pub fn resolve_labels(store: &Store, scope: Scope, names: &[String]) -> Result<Vec<Id>, ToolError> {
    let labels = store.list_labels(scope).map_err(from_core)?;
    names
        .iter()
        .map(|n| {
            let want = normalize(n);
            labels
                .iter()
                .find(|l| normalize(&l.name) == want)
                .map(|l| l.id)
                .ok_or_else(|| {
                    bad(format!(
                        "unknown label '{n}'; available labels: {}",
                        join(labels.iter().map(|l| &l.name))
                    ))
                })
        })
        .collect()
}

pub fn resolve_person(store: &Store, name: &str) -> Result<Id, ToolError> {
    let people = store.list_people().map_err(from_core)?;
    let want = normalize(name);
    people
        .iter()
        .find(|p| normalize(&p.name) == want)
        .map(|p| p.id)
        .ok_or_else(|| {
            bad(format!(
                "unknown person '{name}'; available people: {}",
                join(people.iter().map(|p| &p.name))
            ))
        })
}
