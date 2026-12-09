//! Labels: colored tags that belong to one scope.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::model::{ensure_writable, non_empty, validate_color};
use crate::text::normalize;
use crate::{Error, Id, Project, Result, Row, Scope, Store, Task, Tx};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub id: Id,
    pub scope: Scope,
    pub name: String,
    pub color: String,
}

impl Row for Label {
    const TABLE: &'static str = "labels";
    const JSON_COLUMNS: &'static [&'static str] = &[];
    fn id(&self) -> Id {
        self.id
    }
}

fn ensure_unique(tx: &Tx<'_>, scope: Scope, name: &str, except: Option<Id>) -> Result<()> {
    let wanted = normalize(name);
    let taken = tx
        .query::<Label>("scope = ?1", &[&scope.to_string()])?
        .iter()
        .any(|l| Some(l.id) != except && normalize(&l.name) == wanted);
    if taken {
        return Err(Error::Validation(format!("label already exists: {name}")));
    }
    Ok(())
}

/// The scope must be General or an existing project.
pub(crate) fn ensure_scope(tx: &Tx<'_>, scope: Scope) -> Result<()> {
    if let Scope::Project(id) = scope {
        tx.get::<Project>(id)?;
    }
    Ok(())
}

impl Store {
    pub fn create_label(&mut self, scope: Scope, name: &str, color: &str) -> Result<Label> {
        let name = non_empty("name", name)?;
        validate_color(color)?;
        self.write("Crear etiqueta", |tx| {
            ensure_scope(tx, scope)?;
            ensure_writable(tx, scope)?;
            ensure_unique(tx, scope, &name, None)?;
            let label = Label {
                id: Id::new(),
                scope,
                name,
                color: color.to_owned(),
            };
            tx.insert(&label)?;
            Ok(label)
        })
    }

    pub fn update_label(
        &mut self,
        id: Id,
        name: Option<String>,
        color: Option<String>,
    ) -> Result<Label> {
        let name = name.as_deref().map(|n| non_empty("name", n)).transpose()?;
        if let Some(color) = &color {
            validate_color(color)?;
        }
        self.write("Editar etiqueta", |tx| {
            let label = tx.get::<Label>(id)?;
            ensure_writable(tx, label.scope)?;
            if let Some(name) = name {
                ensure_unique(tx, label.scope, &name, Some(id))?;
                tx.update::<Label>(id, "name", Value::from(name))?;
            }
            if let Some(color) = color {
                tx.update::<Label>(id, "color", Value::from(color))?;
            }
            tx.get(id)
        })
    }

    /// Deletes a label and removes it from every task that has it (archived
    /// ones included), in one write: one undo step brings both back.
    pub fn delete_label(&mut self, id: Id) -> Result<()> {
        self.write("Eliminar etiqueta", |tx| {
            let label = tx.get::<Label>(id)?;
            ensure_writable(tx, label.scope)?;
            let tagged = tx.query::<Task>(
                "scope = ?1 AND label_ids LIKE ?2 ORDER BY number",
                &[&label.scope.to_string(), &format!("%\"{id}\"%")],
            )?;
            for task in tagged {
                if task.label_ids.contains(&id) {
                    let kept: Vec<Id> = task.label_ids.into_iter().filter(|l| *l != id).collect();
                    tx.update::<Task>(task.id, "label_ids", json!(kept))?;
                }
            }
            tx.delete::<Label>(id)
        })
    }

    pub fn list_labels(&self, scope: Scope) -> Result<Vec<Label>> {
        self.query(
            "scope = ?1 ORDER BY name COLLATE NOCASE, id",
            &[&scope.to_string()],
        )
    }
}
