//! Serializable views of core types, shaped for agents: names instead of ids.

use super::errors::from_core;
use super::ToolError;
use chrono::NaiveDate;
use kanstra_core::{
    Collection, DependencyKind, Fact, Label, Link, Note, Phase, Priority, Project, ReminderSetting,
    Scope, Store, Task,
};
use serde::Serialize;
use std::collections::HashMap;

type R<T> = Result<T, ToolError>;

#[derive(Debug, Serialize)]
pub struct TaskView {
    pub id: String,
    pub display_id: String,
    pub title: String,
    /// `None` in list rows (`task_rows`); full views always carry it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub project: Option<String>,
    /// The task's project is archived (read-only); always false in General.
    pub project_archived: bool,
    pub phase: String,
    pub phase_done: bool,
    pub priority: &'static str,
    pub labels: Vec<String>,
    pub assignee: Option<String>,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub pinned: bool,
    pub archived: bool,
    pub reminder: String,
    pub snoozed_until: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ChecklistItemView {
    pub id: String,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Serialize)]
pub struct DependencyItemView {
    pub id: String,
    pub kind: &'static str,
    pub label: String,
    pub resolved: bool,
}

#[derive(Debug, Serialize)]
pub struct TaskDetailView {
    pub task: TaskView,
    pub checklist: Vec<ChecklistItemView>,
    pub dependencies: Vec<DependencyItemView>,
    pub pending_dependencies: u32,
}

#[derive(Debug, Serialize)]
pub struct PhaseView {
    pub name: String,
    pub done: bool,
}

#[derive(Debug, Serialize)]
pub struct SummaryView {
    pub open: u32,
    pub due_this_week: u32,
    /// Display id of the next task, if any.
    pub next_task: Option<String>,
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Serialize)]
pub struct ProjectView {
    pub id: String,
    pub key: String,
    pub name: String,
    /// Name of the collection the project belongs to.
    pub collection: String,
    pub symbol: String,
    pub description: String,
    pub links: Vec<Link>,
    pub facts: Vec<Fact>,
    pub archived: bool,
    pub pinned: bool,
    pub phases: Vec<PhaseView>,
    pub labels: Vec<String>,
    pub summary: SummaryView,
}

#[derive(Debug, Serialize)]
pub struct NoteView {
    pub id: String,
    /// `"general"` or the project key.
    pub scope: String,
    pub title: String,
    pub body: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct CollectionView {
    pub id: String,
    pub name: String,
    pub symbol: String,
    /// Keys of the collection's projects.
    pub projects: Vec<String>,
}

fn priority_name(p: Priority) -> &'static str {
    match p {
        Priority::None => "none",
        Priority::Low => "low",
        Priority::Medium => "medium",
        Priority::High => "high",
        Priority::Urgent => "urgent",
    }
}

fn reminder_text(r: ReminderSetting) -> String {
    match r {
        ReminderSetting::Default => "default".into(),
        ReminderSetting::Off => "off".into(),
        ReminderSetting::DaysBefore(n) => format!("{n} days before"),
    }
}

fn date_text(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn scope_name(store: &Store, scope: Scope) -> R<String> {
    Ok(match scope {
        Scope::General => "general".into(),
        Scope::Project(id) => store.project(id).map_err(from_core)?.key,
    })
}

struct ScopeInfo {
    key: String,
    archived: bool,
    phases: Vec<Phase>,
    labels: Vec<Label>,
}

/// Maps tasks to views, fetching phases, labels, project keys and people once
/// per scope (and once per call) instead of once per task.
pub fn task_views(store: &Store, tasks: &[Task]) -> R<Vec<TaskView>> {
    let people = store.list_people().map_err(from_core)?;
    let mut scopes: HashMap<String, ScopeInfo> = HashMap::new();
    let mut out = Vec::with_capacity(tasks.len());
    for t in tasks {
        let key = t.scope.to_string();
        if !scopes.contains_key(&key) {
            // The display-id prefix ("CX", or the General key) is the same for the whole scope.
            let first = store.display_id(t).map_err(from_core)?;
            let prefix = first
                .rsplit_once('-')
                .map_or(first.as_str(), |(k, _)| k)
                .to_owned();
            let archived = match t.scope {
                Scope::General => false,
                Scope::Project(id) => store.project(id).map_err(from_core)?.archived_at.is_some(),
            };
            let info = ScopeInfo {
                key: prefix,
                archived,
                phases: store.phases(t.scope).map_err(from_core)?,
                labels: store.list_labels(t.scope).map_err(from_core)?,
            };
            scopes.insert(key.clone(), info);
        }
        let info = &scopes[&key];
        let phase = info.phases.iter().find(|p| p.id == t.phase_id);
        out.push(TaskView {
            id: t.id.to_string(),
            display_id: format!("{}-{}", info.key, t.number),
            title: t.title.clone(),
            description: Some(t.description_md.clone()),
            project: match t.scope {
                Scope::General => None,
                Scope::Project(_) => Some(info.key.clone()),
            },
            project_archived: info.archived,
            phase: phase.map(|p| p.name.clone()).unwrap_or_default(),
            phase_done: phase.is_some_and(|p| p.done),
            priority: priority_name(t.priority),
            labels: t
                .label_ids
                .iter()
                .filter_map(|id| {
                    info.labels
                        .iter()
                        .find(|l| l.id == *id)
                        .map(|l| l.name.clone())
                })
                .collect(),
            assignee: t
                .assignee_id
                .and_then(|id| people.iter().find(|p| p.id == id))
                .map(|p| p.name.clone()),
            start_date: t.start_date.map(date_text),
            due_date: t.due_date.map(date_text),
            pinned: t.pinned,
            archived: t.archived_at.is_some(),
            reminder: reminder_text(t.reminder),
            snoozed_until: t
                .snoozed_until
                .map(|d| d.format("%Y-%m-%dT%H:%M").to_string()),
        });
    }
    Ok(out)
}

/// Like `task_views`, without descriptions: the shape of list rows.
pub fn task_rows(store: &Store, tasks: &[Task]) -> R<Vec<TaskView>> {
    let mut rows = task_views(store, tasks)?;
    for r in &mut rows {
        r.description = None;
    }
    Ok(rows)
}

pub fn task_view(store: &Store, t: &Task) -> R<TaskView> {
    Ok(task_views(store, std::slice::from_ref(t))?
        .pop()
        .expect("one view per task"))
}

pub fn task_detail(store: &Store, t: &Task) -> R<TaskDetailView> {
    let checklist = store
        .checklist(t.id)
        .map_err(from_core)?
        .into_iter()
        .map(|c| ChecklistItemView {
            id: c.id.to_string(),
            text: c.text,
            done: c.done,
        })
        .collect();
    let dependencies = store
        .dependencies(t.id)
        .map_err(from_core)?
        .into_iter()
        .map(|d| DependencyItemView {
            id: d.dep.id.to_string(),
            kind: match d.dep.kind {
                DependencyKind::Person => "person",
                DependencyKind::External => "external",
                DependencyKind::Task => "task",
            },
            label: d.label,
            resolved: d.resolved,
        })
        .collect();
    Ok(TaskDetailView {
        task: task_view(store, t)?,
        checklist,
        dependencies,
        pending_dependencies: store.pending_dependency_count(t.id).map_err(from_core)?,
    })
}

pub fn project_view(store: &Store, p: &Project, today: NaiveDate) -> R<ProjectView> {
    let scope = Scope::Project(p.id);
    let s = store.project_summary(scope, today).map_err(from_core)?;
    let next_task = match s.next_task {
        Some(id) => {
            let t = store.task(id).map_err(from_core)?;
            Some(store.display_id(&t).map_err(from_core)?)
        }
        None => None,
    };
    let collection = store
        .list_collections()
        .map_err(from_core)?
        .into_iter()
        .find(|c| c.id == p.collection_id)
        .map(|c| c.name)
        .unwrap_or_default();
    Ok(ProjectView {
        id: p.id.to_string(),
        key: p.key.clone(),
        name: p.name.clone(),
        collection,
        symbol: p.symbol.clone(),
        description: p.description_md.clone(),
        links: p.links.clone(),
        facts: p.facts.clone(),
        archived: p.archived_at.is_some(),
        pinned: p.pinned,
        phases: store
            .phases(scope)
            .map_err(from_core)?
            .into_iter()
            .map(|ph| PhaseView {
                name: ph.name,
                done: ph.done,
            })
            .collect(),
        labels: store
            .list_labels(scope)
            .map_err(from_core)?
            .into_iter()
            .map(|l| l.name)
            .collect(),
        summary: SummaryView {
            open: s.open,
            due_this_week: s.due_this_week,
            next_task,
            done: s.done,
            total: s.total,
        },
    })
}

pub fn note_view(store: &Store, n: &Note) -> R<NoteView> {
    Ok(NoteView {
        id: n.id.to_string(),
        scope: scope_name(store, n.scope)?,
        title: n.title.clone(),
        body: n.body_md.clone(),
        updated_at: n.updated_at.to_rfc3339(),
    })
}

pub fn collection_view(store: &Store, c: &Collection) -> R<CollectionView> {
    Ok(CollectionView {
        id: c.id.to_string(),
        name: c.name.clone(),
        symbol: c.symbol.clone(),
        projects: store
            .list_projects(true)
            .map_err(from_core)?
            .into_iter()
            .filter(|p| p.collection_id == c.id)
            .map(|p| p.key)
            .collect(),
    })
}
