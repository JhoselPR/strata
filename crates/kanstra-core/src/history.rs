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
