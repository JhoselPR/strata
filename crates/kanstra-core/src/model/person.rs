//! People: assignees of tasks, shared across all scopes.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::model::dependency::{Dependency, DependencyKind};
use crate::model::{non_empty, validate_color};
use crate::text::normalize;
use crate::{Error, Id, Result, Row, Store, Task, Tx};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: Id,
    pub name: String,
    pub color: String,
}

impl Row for Person {
    const TABLE: &'static str = "people";
    const JSON_COLUMNS: &'static [&'static str] = &[];
    fn id(&self) -> Id {
        self.id
    }
}

fn ensure_unique(tx: &Tx<'_>, name: &str, except: Option<Id>) -> Result<()> {
    let wanted = normalize(name);
    let taken = tx
        .query::<Person>("1", &[])?
        .iter()
        .any(|p| Some(p.id) != except && normalize(&p.name) == wanted);
    if taken {
        return Err(Error::Validation(format!("person already exists: {name}")));
    }
    Ok(())
}

impl Store {
    pub fn create_person(&mut self, name: &str, color: &str) -> Result<Person> {
        let name = non_empty("name", name)?;
        validate_color(color)?;
        self.write("Crear persona", |tx| {
            ensure_unique(tx, &name, None)?;
            let person = Person {
                id: Id::new(),
                name,
                color: color.to_owned(),
            };
            tx.insert(&person)?;
            Ok(person)
        })
    }

    pub fn update_person(
        &mut self,
        id: Id,
        name: Option<String>,
        color: Option<String>,
    ) -> Result<Person> {
        let name = name.as_deref().map(|n| non_empty("name", n)).transpose()?;
        if let Some(color) = &color {
            validate_color(color)?;
        }
        self.write("Editar persona", |tx| {
            tx.get::<Person>(id)?;
            if let Some(name) = name {
                ensure_unique(tx, &name, Some(id))?;
                tx.update::<Person>(id, "name", Value::from(name))?;
            }
            if let Some(color) = color {
                tx.update::<Person>(id, "color", Value::from(color))?;
            }
            tx.get(id)
        })
    }

    /// Deletes a person: their tasks become unassigned and their dependencies
    /// become external ones reading `"{name}: {note}"`.
    pub fn delete_person(&mut self, id: Id) -> Result<()> {
        self.write("Eliminar persona", |tx| {
            let person = tx.get::<Person>(id)?;
            for task in tx.query::<Task>("assignee_id = ?1", &[&id])? {
                tx.update::<Task>(task.id, "assignee_id", json!(null))?;
            }
            for dep in tx.query::<Dependency>("person_id = ?1", &[&id])? {
                let text = format!("{}: {}", person.name, dep.note);
                tx.update::<Dependency>(dep.id, "kind", json!(DependencyKind::External))?;
                tx.update::<Dependency>(dep.id, "person_id", json!(null))?;
                tx.update::<Dependency>(dep.id, "text", json!(text))?;
            }
            tx.delete::<Person>(id)
        })
    }

    pub fn list_people(&self) -> Result<Vec<Person>> {
        self.query("1 ORDER BY name COLLATE NOCASE, id", &[])
    }
}
