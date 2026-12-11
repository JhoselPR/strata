//! The event log: what changed, when, and who did it.

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::{Id, Origin, Result, Store};

/// One recorded change. For whole-row events `field == "*"`: an insert has no
/// `old`, a delete has no `new`.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub id: Id,
    pub group_id: Id,
    pub at: DateTime<Utc>,
    pub origin: Origin,
    pub table: String,
    pub entity_id: Id,
    pub field: String,
    pub old: Option<Value>,
    pub new: Option<Value>,
}

type RawEvent = (
    Id,
    Id,
    String,
    String,
    String,
    Id,
    String,
    Option<String>,
    Option<String>,
);

impl Store {
    /// Events of one entity, most recent first.
    pub fn history(&self, entity_id: Id) -> Result<Vec<Event>> {
        let mut stmt = self.conn.prepare(
            "SELECT e.id, e.group_id, e.at, e.origin, e.table_name, e.entity_id, e.field, e.old, e.new
             FROM events e JOIN undo_groups g ON g.group_id = e.group_id
             WHERE e.entity_id = ?1
             ORDER BY g.seq DESC, e.id DESC",
        )?;
        let raw = stmt
            .query_map([entity_id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<RawEvent>>>()?;
        raw.into_iter().map(event_from_raw).collect()
    }

    /// Everything that happened to a task, most recent first: its own events, those of
    /// its checklist items and dependencies (including removed ones, via their whole-row
    /// events), and the phase changes of the tasks it depends on while the dependency
    /// existed (they resolve it automatically).
    pub fn task_history(&self, task_id: Id) -> Result<Vec<Event>> {
        let mut stmt = self.conn.prepare(
            "SELECT e.id, e.group_id, e.at, e.origin, e.table_name, e.entity_id, e.field, e.old, e.new
             FROM events e JOIN undo_groups g ON g.group_id = e.group_id
             WHERE e.entity_id = ?1
                OR e.entity_id IN (
                    SELECT c.entity_id FROM events c
                    WHERE c.table_name IN ('checklist_items', 'dependencies')
                      AND c.field = '*'
                      AND COALESCE(json_extract(c.new, '$.task_id'), json_extract(c.old, '$.task_id')) = ?2)
                OR (e.table_name = 'tasks' AND e.field = 'phase_id' AND EXISTS (
                    SELECT 1 FROM events d JOIN undo_groups dg ON dg.group_id = d.group_id
                    WHERE d.table_name = 'dependencies' AND d.field = '*'
                      AND json_extract(d.new, '$.task_id') = ?2
                      AND json_extract(d.new, '$.kind') = 'task'
                      AND json_extract(d.new, '$.target_task_id') = e.entity_id
                      AND dg.seq <= g.seq
                      AND NOT EXISTS (
                          SELECT 1 FROM events r JOIN undo_groups rg ON rg.group_id = r.group_id
                          WHERE r.entity_id = d.entity_id AND r.field = '*'
                            AND r.new IS NULL AND rg.seq <= g.seq)))
             ORDER BY g.seq DESC, e.id DESC",
        )?;
        let raw = stmt
            .query_map(rusqlite::params![task_id, task_id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<RawEvent>>>()?;
        raw.into_iter().map(event_from_raw).collect()
    }
}

fn event_from_raw(raw: RawEvent) -> Result<Event> {
    let (id, group_id, at, origin, table, entity_id, field, old, new) = raw;
    let json = |s: Option<String>| s.map(|s| serde_json::from_str(&s)).transpose();
    Ok(Event {
        id,
        group_id,
        at: serde_json::from_value(Value::String(at))?,
        origin: Origin::parse(&origin)?,
        table,
        entity_id,
        field,
        old: json(old)?,
        new: json(new)?,
    })
}
