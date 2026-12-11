//! Projects: groups of tasks with their own key, phases and context.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::model::phase::default_phases;
use crate::model::{ensure_writable, non_empty, sort_at};
use crate::{ts, Collection, Error, Id, Result, Row, Scope, Store, Task, Theme};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: Id,
    pub collection_id: Id,
    pub name: String,
    pub key: String,
    pub symbol: String,
    pub sort: f64,
    pub pinned: bool,
    #[serde(with = "crate::ts::option")]
    pub archived_at: Option<DateTime<Utc>>,
    pub description_md: String,
    pub links: Vec<Link>,
    pub facts: Vec<Fact>,
    /// `None` means the default theme.
    pub theme: Option<Theme>,
    pub next_number: u32,
    #[serde(with = "crate::ts")]
    pub created_at: DateTime<Utc>,
}

impl Row for Project {
    const TABLE: &'static str = "projects";
    const JSON_COLUMNS: &'static [&'static str] = &["links", "facts", "theme"];
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewProject {
    pub collection_id: Id,
    pub name: String,
    pub key: String,
    pub symbol: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectPatch {
    pub name: Option<String>,
    pub symbol: Option<String>,
    pub description_md: Option<String>,
    pub links: Option<Vec<Link>>,
    pub facts: Option<Vec<Fact>>,
}

/// What the archive view shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Archived {
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
}

/// Key reserved for the General space.
const RESERVED_KEY: &str = "GEN";

/// 2–4 ASCII letters; returned uppercase. `GEN` is reserved.
pub(crate) fn validate_key(key: &str) -> Result<String> {
    let key = key.trim().to_ascii_uppercase();
    let letters = key.chars().all(|c| c.is_ascii_uppercase());
    if !(2..=4).contains(&key.len()) || !letters || key == RESERVED_KEY {
        return Err(Error::InvalidKey(key));
    }
    Ok(key)
}

impl Store {
    /// Creates a project at the end of the list, with the default phases.
    pub fn create_project(&mut self, new: NewProject) -> Result<Project> {
        let name = non_empty("name", &new.name)?;
        let key = validate_key(&new.key)?;
        self.write("project.create", |tx| {
            tx.get::<Collection>(new.collection_id)?;
            if !tx.query::<Project>("key = ?1", &[&key])?.is_empty() {
                return Err(Error::DuplicateKey(key));
            }
            let sorts: Vec<f64> = tx
                .query::<Project>("1 ORDER BY sort, id", &[])?
                .iter()
                .map(|p| p.sort)
                .collect();
            let project = Project {
                id: Id::new(),
                collection_id: new.collection_id,
                name,
                key,
                symbol: new.symbol,
                sort: sort_at(&sorts, sorts.len()),
                pinned: false,
                archived_at: None,
                description_md: String::new(),
                links: Vec::new(),
                facts: Vec::new(),
                theme: None,
                next_number: 1,
                created_at: ts::now(),
            };
            tx.insert(&project)?;
            let locale = crate::model::phase::locale_in(tx.conn())?;
            for phase in default_phases(crate::Scope::Project(project.id), locale) {
                tx.insert(&phase)?;
            }
            Ok(project)
        })
    }

    pub fn update_project(&mut self, id: Id, patch: ProjectPatch) -> Result<Project> {
        let name = patch
            .name
            .as_deref()
            .map(|n| non_empty("name", n))
            .transpose()?;
        self.write("project.edit", |tx| {
            ensure_writable(tx, Scope::Project(id))?;
            let fields = [
                ("name", name.map(Value::from)),
                ("symbol", patch.symbol.map(Value::from)),
                ("description_md", patch.description_md.map(Value::from)),
                ("links", patch.links.map(|v| json!(v))),
                ("facts", patch.facts.map(|v| json!(v))),
            ];
            for (field, value) in fields {
                if let Some(value) = value {
                    tx.update::<Project>(id, field, value)?;
                }
            }
            tx.get(id)
        })
    }

    pub fn project(&self, id: Id) -> Result<Project> {
        self.query::<Project>("id = ?1", &[&id])?
            .pop()
            .ok_or_else(|| Error::NotFound {
                kind: Project::TABLE,
                id: id.to_string(),
            })
    }

    pub fn set_project_pinned(&mut self, id: Id, pinned: bool) -> Result<Project> {
        self.write("project.pin", |tx| {
            ensure_writable(tx, Scope::Project(id))?;
            tx.update::<Project>(id, "pinned", json!(pinned))?;
            tx.get(id)
        })
    }

    /// Moves a project to the end of another collection.
    pub fn move_project_to_collection(&mut self, id: Id, collection_id: Id) -> Result<Project> {
        self.write("project.move", |tx| {
            ensure_writable(tx, Scope::Project(id))?;
            tx.get::<Collection>(collection_id)?;
            let sorts: Vec<f64> = tx
                .query::<Project>(
                    "collection_id = ?1 AND id != ?2 ORDER BY sort, id",
                    &[&collection_id, &id],
                )?
                .iter()
                .map(|p| p.sort)
                .collect();
            tx.update::<Project>(id, "collection_id", json!(collection_id))?;
            tx.update::<Project>(id, "sort", json!(sort_at(&sorts, sorts.len())))?;
            tx.get(id)
        })
    }

    /// Archives a project: hidden from `list_projects(false)` and read-only until restored.
    pub fn archive_project(&mut self, id: Id) -> Result<Project> {
        self.write("project.archive", |tx| {
            ensure_writable(tx, Scope::Project(id))?;
            tx.update::<Project>(id, "archived_at", json!(ts::format(&ts::now())))?;
            tx.get(id)
        })
    }

    pub fn restore_project(&mut self, id: Id) -> Result<Project> {
        self.write("project.restore", |tx| {
            tx.get::<Project>(id)?;
            tx.update::<Project>(id, "archived_at", json!(null))?;
            tx.get(id)
        })
    }

    /// Archived projects, newest archive first; reads no tasks.
    pub fn archived_projects(&self) -> Result<Vec<Project>> {
        self.query("archived_at IS NOT NULL ORDER BY archived_at DESC, id", &[])
    }

    /// Archived projects (only when `project` is `None`) and individually archived
    /// tasks (of `project` if given), newest archive first.
    pub fn list_archived(&self, project: Option<Id>) -> Result<Archived> {
        let projects = match project {
            None => self.query("archived_at IS NOT NULL ORDER BY archived_at DESC, id", &[])?,
            Some(_) => Vec::new(),
        };
        let tasks = match project {
            None => self.query("archived_at IS NOT NULL ORDER BY archived_at DESC, id", &[])?,
            Some(id) => self.query(
                "archived_at IS NOT NULL AND scope = ?1 ORDER BY archived_at DESC, id",
                &[&id.to_string()],
            )?,
        };
        Ok(Archived { projects, tasks })
    }

    /// Pinned projects first, then by `sort`.
    pub fn list_projects(&self, include_archived: bool) -> Result<Vec<Project>> {
        let filter = if include_archived {
            "1"
        } else {
            "archived_at IS NULL"
        };
        self.query(&format!("{filter} ORDER BY pinned DESC, sort, id"), &[])
    }
}
