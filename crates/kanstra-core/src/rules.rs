//! Optional per-phase rules. Off by default: empty rules allow any move.

use serde::{Deserialize, Serialize};

use crate::{Id, Task};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RequiredField {
    Assignee,
    StartDate,
    DueDate,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhaseRules {
    /// Phases a task may come from; empty = any.
    pub only_from: Vec<Id>,
    /// Max non-archived tasks in the phase; `None` = unlimited.
    pub wip_limit: Option<u32>,
    pub required: Vec<RequiredField>,
    pub block_pending_deps: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Violation {
    /// `allowed` holds phase names, in phase order.
    OnlyFrom {
        allowed: Vec<String>,
    },
    WipLimit {
        limit: u32,
    },
    MissingField(RequiredField),
    PendingDependencies(u32),
}

/// Rules broken by moving `task` out of `from` into a phase with `rules`.
/// `scope_phases` is the scope's phases (id, name) in order; `others_in_target`
/// counts non-archived tasks already in the target, excluding `task`.
/// `pending_deps` is the task's unresolved dependency count, computed by the caller.
pub(crate) fn evaluate(
    rules: &PhaseRules,
    task: &Task,
    from: Id,
    scope_phases: &[(Id, String)],
    others_in_target: usize,
    pending_deps: u32,
) -> Vec<Violation> {
    let mut out = Vec::new();
    if !rules.only_from.is_empty() && !rules.only_from.contains(&from) {
        let allowed = scope_phases
            .iter()
            .filter(|(id, _)| rules.only_from.contains(id))
            .map(|(_, name)| name.clone())
            .collect();
        out.push(Violation::OnlyFrom { allowed });
    }
    if let Some(limit) = rules.wip_limit {
        if others_in_target >= limit as usize {
            out.push(Violation::WipLimit { limit });
        }
    }
    for field in &rules.required {
        let present = match field {
            RequiredField::Assignee => task.assignee_id.is_some(),
            RequiredField::StartDate => task.start_date.is_some(),
            RequiredField::DueDate => task.due_date.is_some(),
        };
        if !present {
            out.push(Violation::MissingField(*field));
        }
    }
    if rules.block_pending_deps && pending_deps > 0 {
        out.push(Violation::PendingDependencies(pending_deps));
    }
    out
}
