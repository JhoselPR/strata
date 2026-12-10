//! Persistent undo and redo of the user's own writes.
//!
//! Everything lives in `undo_groups`/`events`, so both survive a restart:
//! - undo reverts the newest user `action` group that is not undone;
//! - redo re-applies the group whose undo is the most recent, while it is still
//!   `redoable` (a fresh user action clears that flag on every group);
//! - MCP groups are never reverted; the conflict check protects their changes.
//!
//! Events are replayed with the raw `Tx` operations (no archived guard, no
//! validation), each checked against the current state just before it is applied.
//! The whole replay is one write: any conflict rolls everything back.

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use crate::write::GroupKind;
use crate::{Error, Id, Origin, Result, Store, Tx};

/// The user's newest not-undone action (partial index `undo_groups_undo_target`).
const UNDO_TARGET: &str = "SELECT group_id, label FROM undo_groups
     WHERE origin = 'user' AND kind = 'action' AND undone = 0
     ORDER BY seq DESC LIMIT 1";

/// The group undone most recently, while still redoable. CROSS JOIN fixes the
/// loop order: the few redoable groups (partial index `undo_groups_redoable`)
/// drive, their undos are found by `undo_groups_undo_of`; never a scan of all
/// groups by `seq`.
const REDO_TARGET: &str = "SELECT o.group_id, o.label
     FROM undo_groups o CROSS JOIN undo_groups u ON u.undo_of = o.group_id
     WHERE o.redoable = 1 AND o.undone = 1 AND u.kind = 'undo'
     ORDER BY u.seq DESC LIMIT 1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Undo,
    Redo,
}

/// The group `dir` would act on: the single selection path shared by undo/redo and
/// the label queries.
fn target(conn: &Connection, dir: Direction) -> Result<Option<(Id, String)>> {
    let sql = match dir {
        Direction::Undo => UNDO_TARGET,
        Direction::Redo => REDO_TARGET,
    };
    Ok(conn
        .query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?)
}

struct Step {
    table: String,
    entity: Id,
    field: String,
    old: Option<Value>,
    new: Option<Value>,
}

/// Bookkeeping fields, never replayed or conflict-checked (and ignored when whole
/// rows are compared):
/// - task-number counters only move forward: reused display ids would re-point
///   `[[CX-5]]` links in notes;
/// - `updated_at` is bumped by any edit, so checking it would make another
///   origin's change to a different field block the undo of the user's.
fn is_bookkeeping(table: &str, field: &str) -> bool {
    (table == "projects" && field == "next_number") || field == "updated_at"
}

/// Undo labels are stable codes, each app shows them in its language. Undo and
/// redo groups store `undo:<code>` / `redo:<code>`. Groups written before codes
/// existed keep their Spanish text, which is returned as is.
const UNDO_TABLE: &[(&str, &str)] = &[
    ("data.import", "Import"),
    ("reminder.set_hour", "Change reminder time"),
    ("reminder.snooze", "Snooze reminder"),
    ("task.complete", "Complete task"),
    ("backup.set_dir", "Change backup folder"),
    ("person.create", "Create person"),
    ("person.edit", "Edit person"),
    ("person.delete", "Delete person"),
    ("phase.create", "Create phase"),
    ("phase.edit", "Edit phase"),
    ("phase.reorder", "Reorder phase"),
    ("phase.delete", "Delete phase"),
    ("phase.rules", "Phase rules"),
    ("task.archive", "Archive task"),
    ("task.restore", "Restore task"),
    ("task.delete", "Delete task"),
    ("task.create", "Create task"),
    ("task.edit", "Edit task"),
    ("task.move_scope", "Move task to another scope"),
    ("task.move", "Move task"),
    ("theme.set", "Change theme"),
    ("project.create", "Create project"),
    ("project.edit", "Edit project"),
    ("project.pin", "Pin project"),
    ("project.move", "Move project"),
    ("project.archive", "Archive project"),
    ("project.restore", "Restore project"),
    ("dependency.add", "Add dependency"),
    ("dependency.resolve", "Resolve dependency"),
    ("dependency.remove", "Remove dependency"),
    ("note.create", "Create note"),
    ("note.edit", "Edit note"),
    ("note.delete", "Delete note"),
    ("checklist.add", "Add checklist item"),
    ("checklist.toggle", "Check checklist item"),
    ("checklist.edit", "Edit checklist item"),
    ("checklist.remove", "Remove checklist item"),
    ("checklist.reorder", "Reorder checklist"),
    ("label.create", "Create label"),
    ("label.edit", "Edit label"),
    ("label.delete", "Delete label"),
    ("task.quick_add", "Quick add task"),
    ("collection.create", "Create collection"),
    ("collection.edit", "Edit collection"),
    ("collection.delete", "Delete collection"),
    ("collection.reorder", "Reorder collection"),
];

/// Every undo-label code, for tests and the apps' string catalogs.
pub const UNDO_CODES: &[&str] = &{
    let mut out = [""; UNDO_TABLE.len()];
    let mut i = 0;
    while i < UNDO_TABLE.len() {
        out[i] = UNDO_TABLE[i].0;
        i += 1;
    }
    out
};

/// English text of an undo-label code; `None` for anything else.
pub fn undo_english(code: &str) -> Option<String> {
    UNDO_TABLE.iter().find(|(c, _)| *c == code).map(|(_, e)| (*e).to_owned())
}

impl Store {
    /// Label of the action `undo` would revert, without applying anything. It is
    /// the newest action even if that one conflicts (it is the one blocking). `None`
    /// if there is nothing to undo, and always for an MCP store.
    pub fn undo_label(&self) -> Result<Option<String>> {
        self.label(Direction::Undo)
    }

    /// Label of the action `redo` would re-apply, without applying anything.
    /// `None` if there is nothing to redo, and always for an MCP store.
    pub fn redo_label(&self) -> Result<Option<String>> {
        self.label(Direction::Redo)
    }

    fn label(&self, dir: Direction) -> Result<Option<String>> {
        if self.origin != Origin::User {
            return Ok(None);
        }
        Ok(target(&self.conn, dir)?.map(|(_, label)| label))
    }

    /// Reverts the user's newest not-undone action. Returns its label, or `None` if
    /// there is nothing to undo (always `None` for an MCP store). Fails with
    /// `UndoConflict`, changing nothing, if anything it touched changed since.
    ///
    /// Undo never skips past a conflicting action: while the newest one conflicts,
    /// every undo returns `UndoConflict`, and older actions stay out of reach until
    /// the user resolves the conflict by hand (e.g. puts the field back).
    ///
    /// `updated_at` is bookkeeping: undo neither bumps nor rewinds it (a task's
    /// `updated_at` keeps the time of its last real edit, by anyone).
    pub fn undo(&mut self) -> Result<Option<String>> {
        if self.origin != Origin::User {
            return Ok(None);
        }
        self.write_as(GroupKind::Undo, "undo", |tx| {
            let Some((group, label)) = target(tx.conn(), Direction::Undo)? else {
                return Ok(None);
            };
            tx.set_undo_of(group, &format!("undo:{label}"))?;
            replay(tx, group, Direction::Undo)?;
            tx.conn().execute(
                "UPDATE undo_groups SET undone = 1, redoable = 1 WHERE group_id = ?1",
                params![group],
            )?;
            Ok(Some(label))
        })
    }

    /// Re-applies the most recently undone group, unless a fresh user action came
    /// after it. Returns its label, or `None` (always `None` for an MCP store).
    /// Fails with `UndoConflict`, changing nothing, if its state changed since.
    ///
    /// Like undo, redo neither bumps nor rewinds `updated_at`.
    pub fn redo(&mut self) -> Result<Option<String>> {
        if self.origin != Origin::User {
            return Ok(None);
        }
        self.write_as(GroupKind::Redo, "redo", |tx| {
            let Some((group, label)) = target(tx.conn(), Direction::Redo)? else {
                return Ok(None);
            };
            tx.set_undo_of(group, &format!("redo:{label}"))?;
            replay(tx, group, Direction::Redo)?;
            tx.conn().execute(
                "UPDATE undo_groups SET undone = 0, redoable = 0 WHERE group_id = ?1",
                params![group],
            )?;
            Ok(Some(label))
        })
    }
}

fn load(tx: &Tx<'_>, group: Id) -> Result<Vec<Step>> {
    let mut stmt = tx.conn().prepare(
        "SELECT table_name, entity_id, field, old, new FROM events
         WHERE group_id = ?1 ORDER BY id",
    )?;
    let raw = stmt
        .query_map([group], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Id>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let json = |s: Option<String>| s.map(|s| serde_json::from_str(&s)).transpose();
    raw.into_iter()
        .map(|(table, entity, field, old, new)| {
            Ok(Step {
                table,
                entity,
                field,
                old: json(old)?,
                new: json(new)?,
            })
        })
        .collect()
}

/// Replays `group`'s events: backwards towards `old` (undo) or forwards towards
/// `new` (redo). A key constraint failure (deleting a row another origin now
/// references, or re-inserting a key or id taken since) is a conflict too; any
/// other failure surfaces as the error it is.
fn replay(tx: &mut Tx<'_>, group: Id, dir: Direction) -> Result<()> {
    let mut steps = load(tx, group)?;
    if dir == Direction::Undo {
        steps.reverse();
    }
    for step in steps {
        apply(tx, step, dir).map_err(|e| match e {
            Error::Db(rusqlite::Error::SqliteFailure(f, _)) if is_key_conflict(f.extended_code) => {
                Error::UndoConflict
            }
            other => other,
        })?;
    }
    Ok(())
}

fn is_key_conflict(extended_code: std::ffi::c_int) -> bool {
    use rusqlite::ffi::{
        SQLITE_CONSTRAINT_FOREIGNKEY, SQLITE_CONSTRAINT_PRIMARYKEY, SQLITE_CONSTRAINT_UNIQUE,
    };
    matches!(
        extended_code,
        SQLITE_CONSTRAINT_FOREIGNKEY | SQLITE_CONSTRAINT_UNIQUE | SQLITE_CONSTRAINT_PRIMARYKEY
    )
}

fn apply(tx: &mut Tx<'_>, step: Step, dir: Direction) -> Result<()> {
    let Step {
        table,
        entity,
        field,
        old,
        new,
    } = step;
    if table == "settings" {
        return apply_setting(tx, &field, old, new, dir);
    }
    if is_bookkeeping(&table, &field) || (field != "*" && !tx.has_column(&table, &field)?) {
        return Ok(());
    }
    // `expected`: what must be there now; `target`: what to leave there.
    let (expected, target) = match dir {
        Direction::Undo => (new, old),
        Direction::Redo => (old, new),
    };
    let malformed = || crate::invalid::invalid("internal", [format!("malformed event on {table}.{field}")]);
    if field == "*" {
        let current = tx.row_json(&table, entity)?;
        if without_bookkeeping(&table, current) != without_bookkeeping(&table, expected) {
            return Err(Error::UndoConflict);
        }
        match target {
            Some(row) => {
                let row = with_counter(tx, &table, entity, row)?;
                tx.insert_json(&table, &row)
            }
            None => {
                if table == "projects" && has_scoped_rows(tx, entity)? {
                    return Err(Error::UndoConflict);
                }
                tx.delete_by_id(&table, entity).map(drop)
            }
        }
    } else {
        let current = tx
            .row_json(&table, entity)?
            .and_then(|mut row| row.get_mut(&field).map(Value::take));
        if current.is_none() || current != expected {
            return Err(Error::UndoConflict);
        }
        tx.update_field_json(&table, entity, &field, target.ok_or_else(malformed)?)
    }
}

/// Whether any row still lives in the project's scope. Those rows have no foreign
/// key to `projects` (`scope` is text), so deleting the project would orphan them.
/// Called just before a replay deletes the row: the group's own rows in it are
/// already gone (they were inserted after it), so any left belong to someone else.
fn has_scoped_rows(tx: &Tx<'_>, project: Id) -> Result<bool> {
    Ok(tx.conn().query_row(
        "SELECT EXISTS (SELECT 1 FROM tasks WHERE scope = ?1)
             OR EXISTS (SELECT 1 FROM notes WHERE scope = ?1)
             OR EXISTS (SELECT 1 FROM labels WHERE scope = ?1)
             OR EXISTS (SELECT 1 FROM phases WHERE scope = ?1)",
        [project],
        |r| r.get(0),
    )?)
}

/// A `settings` event: `field` is the setting key, `old`/`new` its JSON values
/// (null = unset). Checked and replayed like a field event.
fn apply_setting(
    tx: &mut Tx<'_>,
    key: &str,
    old: Option<Value>,
    new: Option<Value>,
    dir: Direction,
) -> Result<()> {
    let (expected, target) = match dir {
        Direction::Undo => (new, old),
        Direction::Redo => (old, new),
    };
    let (expected, target) = (
        expected.unwrap_or(Value::Null),
        target.unwrap_or(Value::Null),
    );
    let current = tx.setting::<Value>(key)?.unwrap_or(Value::Null);
    if current != expected {
        return Err(Error::UndoConflict);
    }
    if target.is_null() {
        tx.clear_setting(key)
    } else {
        tx.set_setting(key, &target)
    }
}

/// A whole row for comparison: its bookkeeping may have moved on legitimately.
fn without_bookkeeping(table: &str, row: Option<Value>) -> Option<Value> {
    row.map(|mut row| {
        if let Some(obj) = row.as_object_mut() {
            obj.retain(|k, _| !is_bookkeeping(table, k));
        }
        row
    })
}

/// A project row about to be re-inserted gets the highest counter it ever had, so
/// numbers handed out before the row was removed are not handed out again.
fn with_counter(tx: &Tx<'_>, table: &str, entity: Id, mut row: Value) -> Result<Value> {
    if table != "projects" {
        return Ok(row);
    }
    let recorded: Option<i64> = tx.conn().query_row(
        "SELECT MAX(CAST(new AS INTEGER)) FROM events
         WHERE table_name = 'projects' AND entity_id = ?1 AND field = 'next_number'",
        [entity],
        |r| r.get(0),
    )?;
    if let (Some(recorded), Some(obj)) = (recorded, row.as_object_mut()) {
        let own = obj.get("next_number").and_then(Value::as_i64).unwrap_or(1);
        obj.insert("next_number".into(), Value::from(own.max(recorded)));
    }
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NewTask;
    use serde_json::json;

    fn plan(store: &Store, sql: &str) -> String {
        let mut stmt = store
            .conn
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap();
        let rows = stmt.query_map([], |r| r.get::<_, String>(3)).unwrap();
        rows.map(|r| r.unwrap()).collect::<Vec<_>>().join(" | ")
    }

    /// The undo/redo lookups and the redo reset run on every write: none of them
    /// may scan the whole (ever-growing) `undo_groups` table, only the small
    /// partial indexes.
    #[test]
    fn undo_bookkeeping_queries_use_partial_indexes() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path(), Origin::User).unwrap();
        let undo = plan(&store, UNDO_TARGET);
        assert!(undo.contains("undo_groups_undo_target"), "{undo}");
        let redo = plan(&store, REDO_TARGET);
        assert!(redo.contains("undo_groups_redoable"), "{redo}");
        assert!(redo.contains("undo_groups_undo_of"), "{redo}");
        assert!(!redo.contains("SCAN u"), "{redo}");
        let clear = plan(&store, crate::write::CLEAR_REDO);
        assert!(clear.contains("undo_groups_redoable"), "{clear}");
    }

    /// Only key constraints (another origin's row in the way, or referencing ours)
    /// are conflicts; any other failure is a real error and surfaces as such.
    #[test]
    fn only_key_constraints_are_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path(), Origin::User).unwrap();
        let t = store
            .create_task(NewTask {
                title: "x".into(),
                ..Default::default()
            })
            .unwrap();
        // A malformed event: replaying it backwards writes NULL into a NOT NULL column.
        store
            .write("roto", |tx| {
                tx.record("tasks", t.id, "title", Value::Null, json!("x"))
            })
            .unwrap();
        match store.undo() {
            Err(Error::Db(rusqlite::Error::SqliteFailure(f, _))) => {
                assert_eq!(f.extended_code, rusqlite::ffi::SQLITE_CONSTRAINT_NOTNULL)
            }
            other => panic!("expected a database error, got {other:?}"),
        }
        assert_eq!(store.task(t.id).unwrap(), t);
    }
}
