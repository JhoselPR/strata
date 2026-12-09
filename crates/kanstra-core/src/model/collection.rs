//! Collections: the top-level groups of projects in the sidebar.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::model::{non_empty, sort_at, validate_color};
use crate::{ts, Id, Result, Row, Store};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub id: Id,
    pub name: String,
    pub symbol: String,
    pub color: String,
    pub sort: f64,
    #[serde(with = "crate::ts")]
    pub created_at: DateTime<Utc>,
}

impl Row for Collection {
    const TABLE: &'static str = "collections";
    const JSON_COLUMNS: &'static [&'static str] = &[];
    fn id(&self) -> Id {
        self.id
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewCollection {
    pub name: String,
    pub symbol: String,
    pub color: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CollectionPatch {
    pub name: Option<String>,
    pub symbol: Option<String>,
    pub color: Option<String>,
}

const ORDER: &str = "ORDER BY sort, id";

impl Store {
    /// Creates a collection at the end of the list.
    pub fn create_collection(&mut self, new: NewCollection) -> Result<Collection> {
        let name = non_empty("name", &new.name)?;
        validate_color(&new.color)?;
        self.write("Crear colección", |tx| {
            let sorts: Vec<f64> = tx
                .query::<Collection>(&format!("1 {ORDER}"), &[])?
                .iter()
                .map(|c| c.sort)
                .collect();
            let collection = Collection {
                id: Id::new(),
                name,
                symbol: new.symbol,
                color: new.color,
                sort: sort_at(&sorts, sorts.len()),
                created_at: ts::now(),
            };
            tx.insert(&collection)?;
            Ok(collection)
        })
    }

    pub fn update_collection(&mut self, id: Id, patch: CollectionPatch) -> Result<Collection> {
        let name = patch
            .name
            .as_deref()
            .map(|n| non_empty("name", n))
            .transpose()?;
        if let Some(color) = &patch.color {
            validate_color(color)?;
        }
        self.write("Editar colección", |tx| {
            tx.get::<Collection>(id)?;
            let fields = [
                ("name", name),
                ("symbol", patch.symbol),
                ("color", patch.color),
            ];
            for (field, value) in fields {
                if let Some(value) = value {
                    tx.update::<Collection>(id, field, json!(value))?;
                }
            }
            tx.get(id)
        })
    }

    /// All collections, ordered by `sort`.
    pub fn list_collections(&self) -> Result<Vec<Collection>> {
        self.query(&format!("1 {ORDER}"), &[])
    }

    /// Moves a collection to position `index` of the list (past the end = last).
    pub fn reorder_collection(&mut self, id: Id, index: usize) -> Result<()> {
        self.write("Reordenar colección", |tx| {
            tx.get::<Collection>(id)?;
            let sorts: Vec<f64> = tx
                .query::<Collection>(&format!("id != ?1 {ORDER}"), &[&id])?
                .iter()
                .map(|c| c.sort)
                .collect();
            tx.update::<Collection>(id, "sort", json!(sort_at(&sorts, index)))
        })
    }
}
