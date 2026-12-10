//! Tools that create, edit, move and archive tasks. Each opens a store as
//! `Origin::Mcp` (via `Ctx::store`), so every change is recorded as the agent's.

use super::args::*;
use super::errors::{created_but_failed, from_core_in, violations_text};
use super::view::*;
use super::{Ctx, Tool, ToolError};
use kanstra_core::text::normalize;
use kanstra_core::{
    parse_quick_add, Error, Id, MoveTo, NewTask, Priority, Scope, Store, Task, TaskPatch,
};
use serde_json::{json, Value};

const SCOPE_HELP: &str = "\"general\" or a project key such as CX (any case) or its UUID.";
const TASK_HELP: &str = "Display id such as CX-14, or UUID.";
const FORCE_HELP: &str = "Override the phase rules (WIP limit, only-from, required fields, pending dependencies); the override is recorded in the history. Default false.";

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn priority_schema() -> Value {
    json!({"type": "string", "enum": ["none", "low", "medium", "high", "urgent"], "description": "Task priority."})
}

fn invalid(msg: String) -> ToolError {
    ToolError::InvalidArgs(msg)
}

fn to_json<T: serde::Serialize>(v: T) -> Result<Value, ToolError> {
    serde_json::to_value(v).map_err(|e| ToolError::Failed(format!("internal error: {e}")))
}

fn priority(args: &Value) -> Result<Option<Priority>, ToolError> {
    Ok(match opt_str(args, "priority")? {
        None => None,
        Some(s) => Some(match s.trim().to_lowercase().as_str() {
            "none" => Priority::None,
            "low" => Priority::Low,
            "medium" => Priority::Medium,
            "high" => Priority::High,
            "urgent" => Priority::Urgent,
            _ => {
                return Err(invalid(format!(
                    "argument priority must be one of none, low, medium, high, urgent, got '{s}'"
                )))
            }
        }),
    })
}

/// Fields that cannot be cleared: an explicit `null` is an error, not "absent".
fn reject_null(args: &Value, keys: &[&str]) -> Result<(), ToolError> {
    for k in keys {
        if args.get(*k).is_some_and(Value::is_null) {
            return Err(invalid(format!("argument {k} cannot be null")));
        }
    }
    Ok(())
}

/// Absent -> `None`; `null` -> `Some(None)`; a value -> `Some(Some(v))`.
fn nullable<T>(
    args: &Value,
    key: &str,
    parse: impl FnOnce(&Value, &str) -> Result<Option<T>, ToolError>,
) -> Result<Option<Option<T>>, ToolError> {
    match args.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(_) => Ok(Some(parse(args, key)?)),
    }
}

fn task_json(store: &Store, t: &Task) -> Result<Value, ToolError> {
    to_json(task_view(store, t)?)
}

/// Error text when a task was created but its description could not be saved.
pub fn description_failure_message(display_id: &str, cause: &str) -> String {
    created_but_failed(
        &format!("task {display_id}"),
        "its description could not be saved",
        cause,
        &format!("use update_task with task {display_id} to set the description"),
    )
}

fn display_or_uuid(store: &Store, t: &Task) -> String {
    store.display_id(t).unwrap_or_else(|_| t.id.to_string())
}

/// Takes a task that was just created in (or relocated to) its scope's first
/// phase on to `phase_id`, evaluating that phase's rules like `move_task`.
/// `lead` says what already happened ("created CX-8", "moved GEN-1 to CX as
/// CX-8"); a refusal names the task and the phase it stayed in.
fn settle_phase(
    store: &mut Store,
    task: Task,
    phase_id: Option<Id>,
    force: bool,
    lead: &str,
) -> Result<Task, ToolError> {
    let Some(phase_id) = phase_id.filter(|p| *p != task.phase_id) else {
        return Ok(task);
    };
    let to = MoveTo {
        phase_id,
        before: None,
    };
    store.move_task(task.id, to, force).map_err(|e| {
        let phases = store.phases(task.scope).unwrap_or_default();
        let name = |id: Id| {
            phases
                .iter()
                .find(|p| p.id == id)
                .map_or_else(|| id.to_string(), |p| p.name.clone())
        };
        let display = display_or_uuid(store, &task);
        let (current, wanted) = (name(task.phase_id), name(phase_id));
        let cause = match e {
            Error::RuleViolation(vs) => format!(
                "{}\nThe task exists: do not repeat this call. To move it anyway, call move_task with task {display}, phase \"{wanted}\" and force: true; the override is recorded in the history.",
                violations_text(&vs)
            ),
            e => from_core_in(store, e).message().to_owned(),
        };
        ToolError::Failed(format!(
            "{lead} in '{current}'; could not move it to '{wanted}': {cause}"
        ))
    })
}

fn create_task(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let title = req_str(args, "title")?.to_owned();
    let force = opt_bool(args, "force")?.unwrap_or(false);
    let mut store = ctx.store()?;
    let scope = match opt_str(args, "scope")? {
        Some(s) => resolve_scope(&store, s)?,
        None => Scope::General,
    };
    let label_ids = match opt_str_list(args, "labels")? {
        Some(names) => resolve_labels(&store, scope, &names)?,
        None => Vec::new(),
    };
    let assignee_id = opt_str(args, "assignee")?
        .map(|n| resolve_person(&store, n))
        .transpose()?;
    let phase_id = opt_str(args, "phase")?
        .map(|n| resolve_phase(&store, scope, n))
        .transpose()?;
    // Created in the first phase, then moved: the move evaluates the rules.
    let new = NewTask {
        scope,
        title,
        phase_id: None,
        priority: priority(args)?.unwrap_or_default(),
        label_ids,
        assignee_id,
        start_date: date(args, "start_date")?,
        due_date: date(args, "due_date")?,
    };
    let mut task = store
        .create_task(new)
        .map_err(|e| from_core_in(&store, e))?;
    // NewTask has no description, so it is set right after creation.
    if let Some(d) = opt_str(args, "description")? {
        let patch = TaskPatch {
            description_md: Some(d.to_owned()),
            ..Default::default()
        };
        task = store.update_task(task.id, patch).map_err(|e| {
            let cause = from_core_in(&store, e);
            ToolError::Failed(description_failure_message(
                &display_or_uuid(&store, &task),
                cause.message(),
            ))
        })?;
    }
    let lead = format!("created {}", display_or_uuid(&store, &task));
    let task = settle_phase(&mut store, task, phase_id, force, &lead)?;
    task_json(&store, &task)
}

/// Core's rule for `>phase`: the first phase, in column order, whose name
/// starts with the typed text (both normalized).
fn quick_add_phase(store: &Store, scope: Scope, text: &str) -> Result<Option<Id>, ToolError> {
    let wanted = normalize(text);
    Ok(store
        .phases(scope)
        .map_err(|e| from_core_in(store, e))?
        .into_iter()
        .find(|p| normalize(&p.name).starts_with(&wanted))
        .map(|p| p.id))
}

fn quick_add(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let text = req_str(args, "text")?;
    let mut store = ctx.store()?;
    let scope = match opt_str(args, "scope")? {
        Some(s) => resolve_scope(&store, s)?,
        None => Scope::General,
    };
    let force = opt_bool(args, "force")?.unwrap_or(false);
    let mut parsed = parse_quick_add(text, ctx.today);
    // The phase is applied afterwards with a rule-checked move, not by quick_add.
    let phase_text = parsed.phase.take();
    let phase_id = match &phase_text {
        Some(p) => quick_add_phase(&store, scope, p)?,
        None => None,
    };
    let (task, mut unresolved) = store
        .quick_add(scope, &parsed)
        .map_err(|e| from_core_in(&store, e))?;
    if let (Some(p), None) = (phase_text, phase_id) {
        unresolved.push(p);
    }
    let lead = format!("created {}", display_or_uuid(&store, &task));
    let task = settle_phase(&mut store, task, phase_id, force, &lead)?;
    Ok(json!({ "task": task_json(&store, &task)?, "unresolved": unresolved }))
}

fn update_task(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = req_str(args, "task")?;
    reject_null(
        args,
        &["title", "description", "priority", "labels", "pinned"],
    )?;
    let mut store = ctx.store()?;
    let task = resolve_task(&store, "task", id)?;
    let label_ids = match opt_str_list(args, "labels")? {
        Some(names) => Some(resolve_labels(&store, task.scope, &names)?),
        None => None,
    };
    let patch = TaskPatch {
        title: opt_str(args, "title")?.map(str::to_owned),
        description_md: opt_str(args, "description")?.map(str::to_owned),
        priority: priority(args)?,
        label_ids,
        assignee_id: nullable(args, "assignee", |a, k| {
            opt_str(a, k)?
                .map(|n| resolve_person(&store, n))
                .transpose()
        })?,
        start_date: nullable(args, "start_date", date)?,
        due_date: nullable(args, "due_date", date)?,
        pinned: opt_bool(args, "pinned")?,
        reminder: None,
    };
    let updated = store
        .update_task(task.id, patch)
        .map_err(|e| from_core_in(&store, e))?;
    task_json(&store, &updated)
}

fn move_task(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = req_str(args, "task")?;
    let phase = req_str(args, "phase")?;
    let before = opt_str(args, "before")?;
    let force = opt_bool(args, "force")?.unwrap_or(false);
    let mut store = ctx.store()?;
    let task = resolve_task(&store, "task", id)?;
    let phase_id = resolve_phase(&store, task.scope, phase)?;
    let before_id = match before {
        Some(b) => {
            let other = resolve_task(&store, "before", b)?;
            if other.scope != task.scope {
                return Err(invalid(
                    "argument before must be a task in the same project (or General) as the moved task"
                        .into(),
                ));
            }
            Some(other.id)
        }
        None => None,
    };
    let moved = store
        .move_task(
            task.id,
            MoveTo {
                phase_id,
                before: before_id,
            },
            force,
        )
        .map_err(|e| from_core_in(&store, e))?;
    task_json(&store, &moved)
}

fn complete_task(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = req_str(args, "task")?;
    let force = opt_bool(args, "force")?.unwrap_or(false);
    let mut store = ctx.store()?;
    let task = resolve_task(&store, "task", id)?;
    let done = store
        .complete_task(task.id, force)
        .map_err(|e| from_core_in(&store, e))?;
    task_json(&store, &done)
}

fn move_task_to_project(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = req_str(args, "task")?;
    let target = req_str(args, "scope")?;
    let phase = opt_str(args, "phase")?;
    let force = opt_bool(args, "force")?.unwrap_or(false);
    let mut store = ctx.store()?;
    let task = resolve_task(&store, "task", id)?;
    let scope = resolve_scope(&store, target)?;
    let phase_id = phase.map(|n| resolve_phase(&store, scope, n)).transpose()?;
    let old_display = display_or_uuid(&store, &task);
    // Relocated to the target's first phase, then moved: the move evaluates the rules.
    let moved = store
        .move_task_to_scope(task.id, scope, None)
        .map_err(|e| from_core_in(&store, e))?;
    let new_display = display_or_uuid(&store, &moved);
    // Already moved: nothing below may turn that into an error that hides it.
    let target_name = match scope {
        Scope::General => "general".to_owned(),
        Scope::Project(p) => store
            .project(p)
            .map_or_else(|_| target.to_owned(), |p| p.key),
    };
    let lead = format!("moved {old_display} to {target_name} as {new_display}");
    let moved = settle_phase(&mut store, moved, phase_id, force, &lead)?;
    task_json(&store, &moved)
}

fn archive_task(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = req_str(args, "task")?;
    let force = opt_bool(args, "force")?.unwrap_or(false);
    let mut store = ctx.store()?;
    let task = resolve_task(&store, "task", id)?;
    let archived = store
        .archive_task(task.id, force)
        .map_err(|e| from_core_in(&store, e))?;
    task_json(&store, &archived)
}

fn restore_task(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = req_str(args, "task")?;
    let mut store = ctx.store()?;
    let task = resolve_task(&store, "task", id)?;
    let restored = store
        .restore_task(task.id)
        .map_err(|e| from_core_in(&store, e))?;
    task_json(&store, &restored)
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "create_task",
            description: "Creates a task in General or in a project and returns it. Labels and the assignee must already exist (use quick_add to create new labels). The task goes to the first phase; with phase it is then moved there, and that phase's rules apply as with move_task (force: true overrides them). If the rules refuse, the task still exists in the first phase and the error names it.",
            input_schema: schema(
                json!({
                    "scope": {"type": "string", "description": format!("{SCOPE_HELP} Default \"general\".")},
                    "title": {"type": "string", "description": "Task title."},
                    "description": {"type": "string", "description": "Markdown description."},
                    "priority": priority_schema(),
                    "labels": {"type": "array", "items": {"type": "string"}, "description": "Names of existing labels of the scope."},
                    "assignee": {"type": "string", "description": "Name of an existing person."},
                    "start_date": {"type": "string", "description": "YYYY-MM-DD."},
                    "due_date": {"type": "string", "description": "YYYY-MM-DD."},
                    "phase": {"type": "string", "description": "Phase name of the scope (default: the first phase)."},
                    "force": {"type": "boolean", "description": FORCE_HELP},
                }),
                &["title"],
            ),
            read_only: false,
            run: create_task,
        },
        Tool {
            name: "quick_add",
            description: "Creates a task from one line of quick-add text and returns it with `unresolved`, the typed names that matched nothing. Words separated by spaces; the keywords are Spanish and ignore case and accents. #label: a label of the scope (created if missing). Priority: !urgente, !alta, !media or !baja. @person: an existing person. Due date: ^hoy, ^mañana, a weekday ^lun ^mar ^mie ^jue ^vie ^sab ^dom (the next one, today included), ^DD/MM (next occurrence) or ^YYYY-MM-DD. Phase: >name or >\"multi word phase\" (a name or its prefix; default the first phase). Any other word, or a token that does not parse (e.g. !high), stays in the title. A phase's rules apply as with move_task (force: true overrides them); if they refuse, the task still exists in the first phase and the error names it. Example: \"Pagar factura #finanzas !alta ^mañana\" creates \"Pagar factura\" with label finanzas, high priority, due tomorrow.",
            input_schema: schema(
                json!({
                    "text": {"type": "string", "description": "Quick-add text (syntax in the tool description), e.g. \"Pagar factura #finanzas !alta ^mañana\"."},
                    "scope": {"type": "string", "description": format!("{SCOPE_HELP} Default \"general\".")},
                    "force": {"type": "boolean", "description": FORCE_HELP},
                }),
                &["text"],
            ),
            read_only: false,
            run: quick_add,
        },
        Tool {
            name: "update_task",
            description: "Edits a task and returns it. Only the fields you pass change. assignee, start_date and due_date accept null to clear the value; labels replaces the whole list ([] removes all labels).",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": TASK_HELP},
                    "title": {"type": "string", "description": "New title."},
                    "description": {"type": "string", "description": "New Markdown description."},
                    "priority": priority_schema(),
                    "labels": {"type": "array", "items": {"type": "string"}, "description": "Names of existing labels; replaces the current ones."},
                    "assignee": {"type": ["string", "null"], "description": "Name of an existing person, or null to remove the assignee."},
                    "start_date": {"type": ["string", "null"], "description": "YYYY-MM-DD, or null to remove it."},
                    "due_date": {"type": ["string", "null"], "description": "YYYY-MM-DD, or null to remove it."},
                    "pinned": {"type": "boolean", "description": "Pin or unpin the task."},
                }),
                &["task"],
            ),
            read_only: false,
            run: update_task,
        },
        Tool {
            name: "move_task",
            description: "Moves a task to a phase of its own project (or General) and returns it. It is placed last in the phase, or before another task of the same scope. If the phase rules refuse the move, the error explains why; retry with force: true to override (recorded in the history).",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": TASK_HELP},
                    "phase": {"type": "string", "description": "Phase name in the task's project."},
                    "before": {"type": "string", "description": "Task (display id or UUID, same project) to place it before."},
                    "force": {"type": "boolean", "description": FORCE_HELP},
                }),
                &["task", "phase"],
            ),
            read_only: false,
            run: move_task,
        },
        Tool {
            name: "complete_task",
            description: "Moves a task to the first done phase of its project and returns it. Phase rules apply unless force is true.",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": TASK_HELP},
                    "force": {"type": "boolean", "description": FORCE_HELP},
                }),
                &["task"],
            ),
            read_only: false,
            run: complete_task,
        },
        Tool {
            name: "move_task_to_project",
            description: "Moves a task to another project or to General and returns it. It gets a new display id there; labels missing in the target are dropped and dependencies on tasks of the old scope become external ones. It lands in the target's first phase; with phase it is then moved there, and that phase's rules apply as with move_task (force: true overrides them). If the rules refuse, the task stays in the target's first phase and the error names it.",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": TASK_HELP},
                    "scope": {"type": "string", "description": format!("Target: {SCOPE_HELP}")},
                    "phase": {"type": "string", "description": "Phase name in the target (default: its first phase)."},
                    "force": {"type": "boolean", "description": FORCE_HELP},
                }),
                &["task", "scope"],
            ),
            read_only: false,
            run: move_task_to_project,
        },
        Tool {
            name: "archive_task",
            description: "Archives a task (reversible, not a deletion) and returns it. Refused if other open tasks depend on it, unless force is true.",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": TASK_HELP},
                    "force": {"type": "boolean", "description": "Archive even if other open tasks depend on it. Default false."},
                }),
                &["task"],
            ),
            read_only: false,
            run: archive_task,
        },
        Tool {
            name: "restore_task",
            description: "Restores an archived task and returns it.",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": TASK_HELP},
                }),
                &["task"],
            ),
            read_only: false,
            run: restore_task,
        },
    ]
}
