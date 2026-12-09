//! Checklist items: the small steps inside a task.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::model::{non_empty, sort_at, writable_task};
use crate::{Id, Result, Row, Store, Tx};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChecklistItem {
    pub id: Id,
    pub task_id: Id,
    pub text: String,
    pub done: bool,
    pub sort: f64,
}

impl Row for ChecklistItem {
    const TABLE: &'static str = "checklist_items";
    const JSON_COLUMNS: &'static [&'static str] = &[];
    fn id(&self) -> Id {
        self.id
    }
}

/// Sort keys of the task's items other than `except`, ascending.
fn sorts(tx: &Tx<'_>, task_id: Id, except: Option<Id>) -> Result<Vec<f64>> {
    Ok(tx
        .query::<ChecklistItem>("task_id = ?1 ORDER BY sort, id", &[&task_id])?
        .into_iter()
        .filter(|i| Some(i.id) != except)
        .map(|i| i.sort)
        .collect())
}

impl Store {
    /// Appends an item to the task's checklist.
    pub fn add_checklist_item(&mut self, task_id: Id, text: &str) -> Result<ChecklistItem> {
        let text = non_empty("text", text)?;
        self.write("Añadir elemento de checklist", |tx| {
            writable_task(tx, task_id)?;
            let sort = sort_at(&sorts(tx, task_id, None)?, usize::MAX);
            let item = ChecklistItem {
                id: Id::new(),
                task_id,
                text,
                done: false,
                sort,
            };
            tx.insert(&item)?;
            Ok(item)
        })
    }

    pub fn set_checklist_done(&mut self, id: Id, done: bool) -> Result<ChecklistItem> {
        self.write("Marcar elemento de checklist", |tx| {
            writable_task(tx, tx.get::<ChecklistItem>(id)?.task_id)?;
            tx.update::<ChecklistItem>(id, "done", json!(done))?;
            tx.get(id)
        })
    }

    pub fn update_checklist_text(&mut self, id: Id, text: &str) -> Result<ChecklistItem> {
        let text = non_empty("text", text)?;
        self.write("Editar elemento de checklist", |tx| {
            writable_task(tx, tx.get::<ChecklistItem>(id)?.task_id)?;
            tx.update::<ChecklistItem>(id, "text", json!(text))?;
            tx.get(id)
        })
    }

    pub fn remove_checklist_item(&mut self, id: Id) -> Result<()> {
        self.write("Quitar elemento de checklist", |tx| {
            writable_task(tx, tx.get::<ChecklistItem>(id)?.task_id)?;
            tx.delete::<ChecklistItem>(id)
        })
    }

    /// Moves the item so it ends up at `index` (0-based) in the list; past the end means last.
    pub fn reorder_checklist_item(&mut self, id: Id, index: usize) -> Result<ChecklistItem> {
        self.write("Reordenar checklist", |tx| {
            let item = tx.get::<ChecklistItem>(id)?;
            writable_task(tx, item.task_id)?;
            let sort = sort_at(&sorts(tx, item.task_id, Some(id))?, index);
            tx.update::<ChecklistItem>(id, "sort", json!(sort))?;
            tx.get(id)
        })
    }

    /// The task's items in order.
    pub fn checklist(&self, task_id: Id) -> Result<Vec<ChecklistItem>> {
        self.query("task_id = ?1 ORDER BY sort, id", &[&task_id])
    }
}
