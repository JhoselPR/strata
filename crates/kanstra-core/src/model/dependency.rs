//! Dependencies: what blocks a task. A person, something external, or another
//! task of the same scope (never a cycle).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::model::{non_empty, sort_at, writable_task};
use crate::{Error, Id, Person, Phase, Result, Row, Store, Task, Tx};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DependencyKind {
    Person,
    External,
    Task,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dependency {
    pub id: Id,
    pub task_id: Id,
    pub kind: DependencyKind,
    pub person_id: Option<Id>,
    pub note: String,
    pub text: Option<String>,
    pub target_task_id: Option<Id>,
    pub resolved_manual: bool,
    pub sort: f64,
}

impl Row for Dependency {
    const TABLE: &'static str = "dependencies";
    const JSON_COLUMNS: &'static [&'static str] = &[];
    fn id(&self) -> Id {
        self.id
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum NewDependency {
    Person { person_id: Id, note: String },
    External { text: String },
    Task { task_id: Id },
}

/// A dependency as shown: `resolved` and `label` are computed on read.
#[derive(Debug, Clone, PartialEq)]
pub struct DependencyView {
    pub dep: Dependency,
    pub resolved: bool,
    pub label: String,
}

/// Number of unresolved dependencies among `deps`. A task dependency is resolved
/// when `task_done` says its target sits in a `done` phase; others by `resolved_manual`.
fn count_pending(deps: &[Dependency], task_done: impl Fn(Id) -> Result<bool>) -> Result<u32> {
    let mut pending = 0;
    for d in deps {
        let resolved = match (d.kind, d.target_task_id) {
            (DependencyKind::Task, Some(target)) => task_done(target)?,
            _ => d.resolved_manual,
        };
        if !resolved {
            pending += 1;
        }
    }
    Ok(pending)
}

/// Pending dependency count of `task_id`, read inside a write.
pub(crate) fn pending_in_tx(tx: &Tx<'_>, task_id: Id) -> Result<u32> {
    let deps = tx.query::<Dependency>("task_id = ?1", &[&task_id])?;
    count_pending(&deps, |target| {
        let phase = tx.get::<Task>(target)?.phase_id;
        Ok(tx.get::<Phase>(phase)?.done)
    })
}

/// Whether `from` already depends on `goal` through task dependencies.
fn reaches(tx: &Tx<'_>, from: Id, goal: Id) -> Result<bool> {
    let mut seen = HashSet::new();
    let mut stack = vec![from];
    while let Some(current) = stack.pop() {
        if current == goal {
            return Ok(true);
        }
        if !seen.insert(current) {
            continue;
        }
        let edges = tx.query::<Dependency>("task_id = ?1 AND kind = 'task'", &[&current])?;
        stack.extend(edges.into_iter().filter_map(|d| d.target_task_id));
    }
    Ok(false)
}

impl Store {
    pub fn add_dependency(&mut self, task_id: Id, new: NewDependency) -> Result<Dependency> {
        let new = match new {
            NewDependency::External { text } => NewDependency::External {
                text: non_empty("text", &text)?,
            },
            other => other,
        };
        self.write("Añadir dependencia", |tx| {
            let task = writable_task(tx, task_id)?;
            let mut dep = Dependency {
                id: Id::new(),
                task_id,
                kind: DependencyKind::External,
                person_id: None,
                note: String::new(),
                text: None,
                target_task_id: None,
                resolved_manual: false,
                sort: 0.0,
            };
            match new {
                NewDependency::Person { person_id, note } => {
                    tx.get::<Person>(person_id)?;
                    dep.kind = DependencyKind::Person;
                    dep.person_id = Some(person_id);
                    dep.note = note.trim().to_owned();
                }
                NewDependency::External { text } => dep.text = Some(text),
                NewDependency::Task { task_id: target } => {
                    if target == task_id {
                        return Err(Error::Validation("a task cannot depend on itself".into()));
                    }
                    if tx.get::<Task>(target)?.scope != task.scope {
                        return Err(Error::Validation(
                            "a task can only depend on tasks of its own scope".into(),
                        ));
                    }
                    if reaches(tx, target, task_id)? {
                        return Err(Error::DependencyCycle);
                    }
                    dep.kind = DependencyKind::Task;
                    dep.target_task_id = Some(target);
                }
            }
            let sorts: Vec<f64> = tx
                .query::<Dependency>("task_id = ?1 ORDER BY sort, id", &[&task_id])?
                .into_iter()
                .map(|d| d.sort)
                .collect();
            dep.sort = sort_at(&sorts, sorts.len());
            tx.insert(&dep)?;
            Ok(dep)
        })
    }

    /// Marks a person or external dependency as resolved or not. Task dependencies
    /// resolve by their target's phase, so they are refused with `Validation`.
    pub fn set_dependency_resolved(&mut self, id: Id, resolved: bool) -> Result<Dependency> {
        self.write("Resolver dependencia", |tx| {
            let dep = tx.get::<Dependency>(id)?;
            writable_task(tx, dep.task_id)?;
            if dep.kind == DependencyKind::Task {
                return Err(Error::Validation(
                    "a task dependency resolves when its target is done".into(),
                ));
            }
            tx.update::<Dependency>(id, "resolved_manual", json!(resolved))?;
            tx.get(id)
        })
    }

    pub fn remove_dependency(&mut self, id: Id) -> Result<()> {
        self.write("Quitar dependencia", |tx| {
            writable_task(tx, tx.get::<Dependency>(id)?.task_id)?;
            tx.delete::<Dependency>(id)
        })
    }

    /// The task's dependencies in order, with computed `resolved` and `label`.
    pub fn dependencies(&self, task_id: Id) -> Result<Vec<DependencyView>> {
        self.task(task_id)?;
        let deps = self.query::<Dependency>("task_id = ?1 ORDER BY sort, id", &[&task_id])?;
        deps.into_iter()
            .map(|dep| {
                let (resolved, label) = match (dep.kind, dep.target_task_id, dep.person_id) {
                    (DependencyKind::Task, Some(target), _) => {
                        let t = self.task(target)?;
                        let done = self
                            .query::<Phase>("id = ?1", &[&t.phase_id])?
                            .first()
                            .is_some_and(|p| p.done);
                        (done, format!("{} {}", self.display_id(&t)?, t.title))
                    }
                    (DependencyKind::Person, _, Some(person)) => {
                        let name = self
                            .query::<Person>("id = ?1", &[&person])?
                            .pop()
                            .map(|p| p.name)
                            .ok_or_else(|| Error::NotFound {
                                kind: Person::TABLE,
                                id: person.to_string(),
                            })?;
                        (dep.resolved_manual, name)
                    }
                    _ => (dep.resolved_manual, dep.text.clone().unwrap_or_default()),
                };
                Ok(DependencyView {
                    dep,
                    resolved,
                    label,
                })
            })
            .collect()
    }

    pub fn pending_dependency_count(&self, task_id: Id) -> Result<u32> {
        Ok(self
            .dependencies(task_id)?
            .iter()
            .filter(|v| !v.resolved)
            .count() as u32)
    }
}
