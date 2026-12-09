//! People: assignees of tasks, shared across all scopes.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::{non_empty, validate_color};
use crate::text::normalize;
use crate::{Error, Id, Result, Row, Store, Tx};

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

    pub fn list_people(&self) -> Result<Vec<Person>> {
        self.query("1 ORDER BY name COLLATE NOCASE, id", &[])
    }
}
