//! Tools for a task's checklist, dependencies and reminder. There is no tool to
//! remove checklist items or dependencies: that would be a permanent deletion.

use super::args::*;
use super::errors::from_core_in;
use super::view::*;
use super::{Ctx, Tool, ToolError};
use kanstra_core::{Id, NewDependency, ReminderSetting, Store, TaskPatch};
use serde_json::{json, Value};

const TASK_HELP: &str = "Display id such as CX-14, or UUID.";

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn invalid(msg: String) -> ToolError {
    ToolError::InvalidArgs(msg)
}

fn detail_json(store: &Store, task: Id) -> Result<Value, ToolError> {
    let t = store.task(task).map_err(|e| from_core_in(store, e))?;
    serde_json::to_value(task_detail(store, &t)?)
        .map_err(|e| ToolError::Failed(format!("internal error: {e}")))
}

fn uuid(args: &Value, key: &str) -> Result<Id, ToolError> {
    req_str(args, key)?
        .trim()
        .parse::<Id>()
        .map_err(|_| invalid(format!("argument {key} must be a UUID")))
}

fn add_checklist_item(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let task = req_str(args, "task")?;
    let text = req_str(args, "text")?;
    let mut store = ctx.store()?;
    let task = resolve_task(&store, task)?;
    let item = store
        .add_checklist_item(task.id, text)
        .map_err(|e| from_core_in(&store, e))?;
    detail_json(&store, item.task_id)
}

fn set_checklist_item(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = uuid(args, "item")?;
    let done = opt_bool(args, "done")?;
    let text = opt_str(args, "text")?;
    if done.is_none() && text.is_none() {
        return Err(invalid("pass at least one of done or text".into()));
    }
    let mut store = ctx.store()?;
    let mut task_id = None;
    // Text first: it is the one that can be refused (empty text).
    if let Some(t) = text {
        let item = store
            .update_checklist_text(id, t)
            .map_err(|e| from_core_in(&store, e))?;
        task_id = Some(item.task_id);
    }
    if let Some(d) = done {
        let item = store
            .set_checklist_done(id, d)
            .map_err(|e| from_core_in(&store, e))?;
        task_id = Some(item.task_id);
    }
    detail_json(&store, task_id.expect("one change was made"))
}

fn add_dependency(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let task = req_str(args, "task")?;
    let person = opt_str(args, "person")?;
    let external = opt_str(args, "external")?;
    let on_task = opt_str(args, "on_task")?;
    let note = opt_str(args, "note")?;
    let given = [person.is_some(), external.is_some(), on_task.is_some()]
        .iter()
        .filter(|b| **b)
        .count();
    if given != 1 {
        return Err(invalid(
            "pass exactly one of person, external or on_task".into(),
        ));
    }
    if note.is_some() && person.is_none() {
        return Err(invalid("note is only valid together with person".into()));
    }
    let mut store = ctx.store()?;
    let task = resolve_task(&store, task)?;
    let new = if let Some(name) = person {
        NewDependency::Person {
            person_id: resolve_person(&store, name)?,
            note: note.unwrap_or_default().to_owned(),
        }
    } else if let Some(text) = external {
        NewDependency::External {
            text: text.to_owned(),
        }
    } else {
        let other = resolve_task(&store, on_task.expect("one target is given"))?;
        NewDependency::Task { task_id: other.id }
    };
    let dep = store
        .add_dependency(task.id, new)
        .map_err(|e| from_core_in(&store, e))?;
    detail_json(&store, dep.task_id)
}

fn set_dependency_resolved(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let id = uuid(args, "dependency")?;
    let resolved = opt_bool(args, "resolved")?
        .ok_or_else(|| invalid("missing required argument: resolved".into()))?;
    let mut store = ctx.store()?;
    let dep = store
        .set_dependency_resolved(id, resolved)
        .map_err(|e| from_core_in(&store, e))?;
    detail_json(&store, dep.task_id)
}

fn reminder_setting(args: &Value) -> Result<ReminderSetting, ToolError> {
    let msg = || {
        invalid(
            "argument reminder must be \"default\", \"off\" or an integer from 0 to 30 (days before)"
                .into(),
        )
    };
    match args.get("reminder") {
        None | Some(Value::Null) => Err(invalid("missing required argument: reminder".into())),
        Some(Value::String(s)) => match s.as_str() {
            "default" => Ok(ReminderSetting::Default),
            "off" => Ok(ReminderSetting::Off),
            _ => Err(msg()),
        },
        Some(v) => match v.as_u64() {
            Some(n) if n <= 30 => Ok(ReminderSetting::DaysBefore(n as u8)),
            _ => Err(msg()),
        },
    }
}

fn set_reminder(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let task = req_str(args, "task")?;
    let setting = reminder_setting(args)?;
    let mut store = ctx.store()?;
    let task = resolve_task(&store, task)?;
    let patch = TaskPatch {
        reminder: Some(setting),
        ..Default::default()
    };
    let updated = store
        .update_task(task.id, patch)
        .map_err(|e| from_core_in(&store, e))?;
    detail_json(&store, updated.id)
}

fn snooze_reminder(ctx: &Ctx, args: &Value) -> Result<Value, ToolError> {
    let task = req_str(args, "task")?;
    let until = datetime(args, "until")?
        .ok_or_else(|| invalid("missing required argument: until".into()))?;
    let mut store = ctx.store()?;
    let task = resolve_task(&store, task)?;
    let updated = store
        .snooze_reminder(task.id, until)
        .map_err(|e| from_core_in(&store, e))?;
    detail_json(&store, updated.id)
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "add_checklist_item",
            description: "Adds a checklist item to a task and returns the updated task with its checklist and dependencies.",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": TASK_HELP},
                    "text": {"type": "string", "description": "Item text."},
                }),
                &["task", "text"],
            ),
            read_only: false,
            run: add_checklist_item,
        },
        Tool {
            name: "set_checklist_item",
            description: "Marks a checklist item done or not done and/or changes its text; returns the updated task. Pass at least one of done or text. Items cannot be removed; use done: false to undo.",
            input_schema: schema(
                json!({
                    "item": {"type": "string", "description": "UUID of the checklist item (see the checklist of get_task)."},
                    "done": {"type": "boolean", "description": "Mark done (true) or not done (false)."},
                    "text": {"type": "string", "description": "New item text."},
                }),
                &["item"],
            ),
            read_only: false,
            run: set_checklist_item,
        },
        Tool {
            name: "add_dependency",
            description: "Makes a task depend on a person, on something external, or on another task of the same project (or General), and returns the updated task. Give exactly one of person, external or on_task. Dependencies on tasks resolve themselves when that task is done; cycles are refused.",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": TASK_HELP},
                    "person": {"type": "string", "description": "Name of an existing person to wait for."},
                    "note": {"type": "string", "description": "Optional note; only valid together with person."},
                    "external": {"type": "string", "description": "Free text describing what is awaited, e.g. \"Vendor reply\"."},
                    "on_task": {"type": "string", "description": "Task (display id or UUID, same project) this task depends on."},
                }),
                &["task"],
            ),
            read_only: false,
            run: add_dependency,
        },
        Tool {
            name: "set_dependency_resolved",
            description: "Marks a person or external dependency resolved or pending again and returns the updated task. Dependencies on tasks cannot be set by hand: they resolve themselves when that task is done. Dependencies cannot be removed.",
            input_schema: schema(
                json!({
                    "dependency": {"type": "string", "description": "UUID of the dependency (see the dependencies of get_task)."},
                    "resolved": {"type": "boolean", "description": "true = resolved, false = pending."},
                }),
                &["dependency", "resolved"],
            ),
            read_only: false,
            run: set_dependency_resolved,
        },
        Tool {
            name: "set_reminder",
            description: "Sets a task's reminder and returns the updated task: \"default\" (use the app's default), \"off\", or a number of days before the due date (0 to 30).",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": TASK_HELP},
                    "reminder": {
                        "oneOf": [
                            {"type": "string", "enum": ["default", "off"]},
                            {"type": "integer", "minimum": 0, "maximum": 30},
                        ],
                        "description": "\"default\", \"off\", or an integer 0-30 (days before the due date).",
                    },
                }),
                &["task", "reminder"],
            ),
            read_only: false,
            run: set_reminder,
        },
        Tool {
            name: "snooze_reminder",
            description: "Postpones a task's reminder until the given local date and time and returns the updated task.",
            input_schema: schema(
                json!({
                    "task": {"type": "string", "description": TASK_HELP},
                    "until": {"type": "string", "description": "YYYY-MM-DDTHH:MM (local time)."},
                }),
                &["task", "until"],
            ),
            read_only: false,
            run: snooze_reminder,
        },
    ]
}
