//! Read-only tools. None of them writes: each opens its own store and drops it
//! before returning.

use super::args::*;
use super::errors::from_core;
use super::view::*;
use super::{Ctx, Tool, ToolError};
use chrono::{Datelike, Duration, NaiveDate};
use kanstra_core::{Origin, Scope, SearchKind, Store, TaskQuery};
use serde_json::{json, Value};

const SCOPE_HELP: &str = "\"general\" or a project key such as CX (any case) or its UUID.";
/// Page size bounds of `list_tasks`, and the most results `search` returns.
const LIST_DEFAULT: u32 = 50;
const LIST_MAX: u32 = 200;
const SEARCH_DEFAULT: u32 = 20;
const SEARCH_MAX: u32 = 100;

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn day_text(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn search(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let query = req_str(args, "query")?;
    let limit = opt_count(args, "limit", SEARCH_DEFAULT, SEARCH_MAX)? as usize;
    let store = ctx.store()?;
    let hits = store.search(query, limit).map_err(from_core)?;
    let mut items = Vec::with_capacity(hits.len());
    for h in hits {
        let kind = match h.kind {
            SearchKind::Task => "task",
            SearchKind::Project => "project",
            SearchKind::Collection => "collection",
            SearchKind::Note => "note",
        };
        let mut item = json!({
            "kind": kind,
            "id": h.id.to_string(),
            "title": h.title,
            "snippet": h.snippet,
            "archived": h.archived,
        });
        if h.kind == SearchKind::Task {
            let task = store.task(h.id).map_err(from_core)?;
            item["display_id"] = json!(store.display_id(&task).map_err(from_core)?);
        }
        if h.kind == SearchKind::Project {
            item["key"] = json!(store.project(h.id).map_err(from_core)?.key);
        }
        items.push(item);
    }
    Ok(json!({ "items": items }))
}

fn list_collections(ctx: &Ctx, _args: &Value) -> Result<Value, ToolError> {
    let store = ctx.store()?;
    let items = store
        .list_collections()
        .map_err(from_core)?
        .iter()
        .map(|c| collection_view(&store, c))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({ "items": items }))
}

fn list_projects(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let include_archived = opt_bool(args, "include_archived")?.unwrap_or(false);
    let store = ctx.store()?;
    let items = store
        .list_projects(include_archived)
        .map_err(from_core)?
        .iter()
        .map(|p| {
            let v = project_view(&store, p, ctx.today)?;
            Ok(json!({
                "key": v.key,
                "name": v.name,
                "collection": v.collection,
                "symbol": v.symbol,
                "pinned": v.pinned,
                "archived": v.archived,
                "summary": v.summary,
            }))
        })
        .collect::<Result<Vec<_>, ToolError>>()?;
    Ok(json!({ "items": items }))
}

fn get_project(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let key = req_str(args, "project")?;
    let store = ctx.store()?;
    let project = resolve_project(&store, key)?;
    to_json(project_view(&store, &project, ctx.today)?)
}

/// The key of `scope` when it is an archived project.
fn archived_key(store: &Store, scope: Option<Scope>) -> Result<Option<String>, ToolError> {
    Ok(match scope {
        Some(Scope::Project(id)) => {
            let p = store.project(id).map_err(from_core)?;
            p.archived_at.is_some().then_some(p.key)
        }
        _ => None,
    })
}

fn to_json<T: serde::Serialize>(v: T) -> Result<Value, ToolError> {
    serde_json::to_value(v).map_err(|e| ToolError::Failed(format!("internal error: {e}")))
}

fn list_tasks(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let scope_arg = opt_str(args, "scope")?;
    let phase = opt_str(args, "phase")?;
    let labels = opt_str_list(args, "labels")?.unwrap_or_default();
    let assignee = opt_str(args, "assignee")?;
    let this_week = opt_bool(args, "this_week")?.unwrap_or(false);
    let pinned_only = opt_bool(args, "pinned_only")?.unwrap_or(false);
    let include_archived = opt_bool(args, "include_archived")?.unwrap_or(false);
    let limit = opt_count(args, "limit", LIST_DEFAULT, LIST_MAX)? as usize;
    let offset = opt_u32(args, "offset")?.unwrap_or(0) as usize;
    if scope_arg.is_none() && (phase.is_some() || !labels.is_empty()) {
        return Err(ToolError::InvalidArgs(
            "phase and labels need a scope: pass scope as \"general\" or a project key".into(),
        ));
    }
    let store = ctx.store()?;
    let scope = scope_arg.map(|s| resolve_scope(&store, s)).transpose()?;
    if let (Some(key), false) = (archived_key(&store, scope)?, include_archived) {
        return Err(ToolError::InvalidArgs(format!(
            "project {key} is archived; pass include_archived: true"
        )));
    }
    let phase_id = match (scope, phase) {
        (Some(sc), Some(name)) => Some(resolve_phase(&store, sc, name)?),
        _ => None,
    };
    if let Some(sc) = scope {
        // Only to refuse unknown names; the query matches labels by name.
        resolve_labels(&store, sc, &labels)?;
    }
    let assignee_id = assignee.map(|n| resolve_person(&store, n)).transpose()?;
    let query = TaskQuery {
        scope,
        phase_id,
        label_names: labels,
        assignee_id,
        this_week_of: this_week.then_some(ctx.today),
        pinned_only,
        include_archived,
    };
    let tasks = store.list_tasks(&query).map_err(from_core)?;
    let total = tasks.len();
    let page: Vec<_> = tasks.into_iter().skip(offset).take(limit).collect();
    Ok(json!({
        "items": task_rows(&store, &page)?,
        "total": total,
        "offset": offset,
        "truncated": offset + page.len() < total,
    }))
}

fn get_task(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = req_str(args, "task")?;
    let store = ctx.store()?;
    let task = resolve_task(&store, "task", id)?;
    to_json(task_detail(&store, &task)?)
}

fn calendar_week(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let day = date(args, "date")?.unwrap_or(ctx.today);
    let scope_arg = opt_str(args, "scope")?;
    let store = ctx.store()?;
    let scope = scope_arg.map(|s| resolve_scope(&store, s)).transpose()?;
    if let Some(key) = archived_key(&store, scope)? {
        return Err(ToolError::InvalidArgs(format!(
            "project {key} is archived and its tasks are not on the calendar; use list_tasks with scope {key} and include_archived: true"
        )));
    }
    let found = store.calendar_week(scope, day).map_err(from_core)?;
    let monday = day - Duration::days(i64::from(day.weekday().num_days_from_monday()));
    let mut items = Vec::with_capacity(found.len());
    for c in found {
        let task = store.task(c.task_id).map_err(from_core)?;
        items.push(json!({
            "display_id": store.display_id(&task).map_err(from_core)?,
            "title": c.title,
            "from": day_text(c.from),
            "to": day_text(c.to),
            "done": c.done,
        }));
    }
    Ok(json!({
        "week_start": day_text(monday),
        "week_end": day_text(monday + Duration::days(6)),
        "items": items,
    }))
}

fn list_notes(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let scope_arg = req_str(args, "scope")?;
    let store = ctx.store()?;
    let scope: Scope = resolve_scope(&store, scope_arg)?;
    let items: Vec<Value> = store
        .list_notes(scope)
        .map_err(from_core)?
        .iter()
        .map(|n| {
            json!({
                "id": n.id.to_string(),
                "title": n.title,
                "updated_at": n.updated_at.to_rfc3339(),
            })
        })
        .collect();
    Ok(json!({ "items": items }))
}

fn get_note(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = uuid_arg(args, "note")?;
    let store = ctx.store()?;
    let note = store.note(id).map_err(from_core)?;
    to_json(note_view(&store, &note)?)
}

fn list_people(ctx: &Ctx, _args: &Value) -> Result<Value, ToolError> {
    let store = ctx.store()?;
    let items: Vec<Value> = store
        .list_people()
        .map_err(from_core)?
        .iter()
        .map(|p| json!({ "name": p.name }))
        .collect();
    Ok(json!({ "items": items }))
}

fn task_history(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = req_str(args, "task")?;
    let store = ctx.store()?;
    let task = resolve_task(&store, "task", id)?;
    let items: Vec<Value> = store
        .history(task.id)
        .map_err(from_core)?
        .into_iter()
        .take(50)
        .map(|e| {
            json!({
                "at": e.at.to_rfc3339(),
                "origin": match e.origin {
                    Origin::User => "user",
                    Origin::Mcp => "mcp",
                },
                "field": e.field,
                "old": e.old,
                "new": e.new,
            })
        })
        .collect();
    Ok(json!({ "items": items }))
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "search",
            description: "Full-text search over tasks, projects, collections and notes; returns matching items with a snippet; tasks also carry their display id such as CX-14, and projects their key.",
            input_schema: schema(
                json!({
                    "query": {"type": "string", "description": "Words to search for."},
                    "limit": {"type": "integer", "minimum": 0, "maximum": SEARCH_MAX, "description": format!("Maximum number of results (default {SEARCH_DEFAULT}, at most {SEARCH_MAX}; a larger value is an error).")},
                }),
                &["query"],
            ),
            read_only: true,
            run: search,
        },
        Tool {
            name: "list_collections",
            description: "Lists the collections with the keys of the projects they contain.",
            input_schema: schema(json!({}), &[]),
            read_only: true,
            run: list_collections,
        },
        Tool {
            name: "list_projects",
            description: "Lists projects with their key (such as CX), collection, symbol and a progress summary.",
            input_schema: schema(
                json!({
                    "include_archived": {"type": "boolean", "description": "Also list archived projects (default false)."},
                }),
                &[],
            ),
            read_only: true,
            run: list_projects,
        },
        Tool {
            name: "get_project",
            description: "Returns a project's full context: description, links, facts, phases, labels and summary. The project is its key such as CX, or its UUID.",
            input_schema: schema(
                json!({
                    "project": {"type": "string", "description": "Project key such as CX (any case) or UUID."},
                }),
                &["project"],
            ),
            read_only: true,
            run: get_project,
        },
        Tool {
            name: "list_tasks",
            description: "Lists tasks with phase, labels, assignee and dates (no description: use get_task); without scope it covers General and all non-archived projects. Tasks are identified by display ids such as CX-14. Paged: returns {items, total, offset, truncated}; when truncated is true, call again with offset = offset + the number of items.",
            input_schema: schema(
                json!({
                    "scope": {"type": "string", "description": SCOPE_HELP},
                    "phase": {"type": "string", "description": "Phase name or unique prefix; requires scope."},
                    "labels": {"type": "array", "items": {"type": "string"}, "description": "Names of existing labels of the scope that the task must all have; requires scope."},
                    "assignee": {"type": "string", "description": "Name of a person the task is assigned to."},
                    "this_week": {"type": "boolean", "description": "Only tasks scheduled this week or overdue."},
                    "pinned_only": {"type": "boolean", "description": "Only pinned tasks."},
                    "include_archived": {"type": "boolean", "description": "Also include archived tasks and tasks of archived projects; required when scope is an archived project."},
                    "limit": {"type": "integer", "minimum": 0, "maximum": LIST_MAX, "description": format!("Page size (default {LIST_DEFAULT}, at most {LIST_MAX}; a larger value is an error).")},
                    "offset": {"type": "integer", "minimum": 0, "description": "Number of matching tasks to skip (default 0)."},
                }),
                &[],
            ),
            read_only: true,
            run: list_tasks,
        },
        Tool {
            name: "get_task",
            description: "Returns one task with its checklist and dependencies. The task is its display id such as CX-14 (any case) or its UUID.",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": "Display id such as CX-14, or UUID."},
                }),
                &["task"],
            ),
            read_only: true,
            run: get_task,
        },
        Tool {
            name: "calendar_week",
            description: "Returns the tasks scheduled in the Monday to Sunday week containing a date, as display id, title, from, to and done. Archived projects are not on the calendar (an archived project as scope is an error).",
            input_schema: schema(
                json!({
                    "date": {"type": "string", "description": "Any day of the week, as YYYY-MM-DD (default today)."},
                    "scope": {"type": "string", "description": SCOPE_HELP},
                }),
                &[],
            ),
            read_only: true,
            run: calendar_week,
        },
        Tool {
            name: "list_notes",
            description: "Lists the notes of General or of a project, with id, title and last update.",
            input_schema: schema(
                json!({
                    "scope": {"type": "string", "description": SCOPE_HELP},
                }),
                &["scope"],
            ),
            read_only: true,
            run: list_notes,
        },
        Tool {
            name: "get_note",
            description: "Returns a note with its Markdown body. Notes are identified by UUID.",
            input_schema: schema(
                json!({
                    "note": {"type": "string", "description": "Note UUID."},
                }),
                &["note"],
            ),
            read_only: true,
            run: get_note,
        },
        Tool {
            name: "list_people",
            description: "Lists the people tasks can be assigned to, by name.",
            input_schema: schema(json!({}), &[]),
            read_only: true,
            run: list_people,
        },
        Tool {
            name: "task_history",
            description: "Returns the change history of a task, most recent first (at most 50 entries), saying whether the user or the agent made each change. The task is its display id such as CX-14, or its UUID.",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": "Display id such as CX-14, or UUID."},
                }),
                &["task"],
            ),
            read_only: true,
            run: task_history,
        },
    ]
}
