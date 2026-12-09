//! `Store::write`, `Tx` and `Row`: every mutation runs inside a write and is
//! recorded as an event of that write's undo group.
//!
//! `Tx` is built on raw operations keyed by table name and JSON values, so undo
//! can replay events without a Rust type; the generic `Row` methods wrap them.

use chrono::{SecondsFormat, Utc};
use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::{
    params, params_from_iter, Connection, OptionalExtension, ToSql, TransactionBehavior,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};

use crate::{Error, Id, Origin, Result, Store};

/// A struct stored as one row of `TABLE`. SQL columns are named like its serde fields.
pub trait Row: Serialize + DeserializeOwned {
    const TABLE: &'static str;
    /// Columns stored as JSON text (must match the crate's table registry).
    const JSON_COLUMNS: &'static [&'static str];
    fn id(&self) -> Id;
}

/// Tables `Tx` may touch, with the columns that hold JSON text.
/// Only names from this list are ever interpolated into SQL.
/// Each new `Row` table adds one entry.
const TABLES: &[(&str, &[&str])] = &[("collections", &[])];

fn known_table(table: &str) -> Result<&'static str> {
    TABLES
        .iter()
        .find(|(name, _)| *name == table)
        .map(|(name, _)| *name)
        .ok_or_else(|| Error::Validation(format!("unknown table: {table}")))
}

pub(crate) fn json_columns(table: &str) -> &'static [&'static str] {
    TABLES
        .iter()
        .find(|(name, _)| *name == table)
        .map_or(&[], |(_, json)| *json)
}

fn table_of<R: Row>() -> &'static str {
    debug_assert_eq!(
        R::JSON_COLUMNS,
        json_columns(R::TABLE),
        "Row::JSON_COLUMNS disagrees with the table registry for {}",
        R::TABLE
    );
    R::TABLE
}

/// How a column's SQL value maps to JSON.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// JSON text: `serde_json::to_string` / `from_str`.
    Json,
    /// Declared `BOOLEAN`: stored 0/1, read back as a JSON bool.
    Bool,
    /// Declared `REAL`: numbers always read back as floats.
    Real,
    /// Scalars as is: string ↔ TEXT, number ↔ INTEGER/REAL, null ↔ NULL.
    Plain,
}

struct Column {
    name: String,
    kind: Kind,
}

fn columns(conn: &Connection, table: &'static str) -> Result<Vec<Column>> {
    let json = json_columns(table);
    let mut stmt = conn.prepare_cached("SELECT name, type FROM pragma_table_info(?1)")?;
    let rows = stmt.query_map([table], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    rows.map(|row| {
        let (name, decl) = row?;
        let kind = if json.contains(&name.as_str()) {
            Kind::Json
        } else if decl.eq_ignore_ascii_case("BOOLEAN") {
            Kind::Bool
        } else if decl.eq_ignore_ascii_case("REAL") {
            Kind::Real
        } else {
            Kind::Plain
        };
        Ok(Column { name, kind })
    })
    .collect()
}

fn column<'c>(cols: &'c [Column], table: &str, field: &str) -> Result<&'c Column> {
    cols.iter()
        .find(|c| c.name == field)
        .ok_or_else(|| Error::Validation(format!("{table} has no field {field}")))
}

fn quote(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

fn to_sql(v: &Value, kind: Kind) -> Result<SqlValue> {
    if kind == Kind::Json {
        return Ok(SqlValue::Text(serde_json::to_string(v)?));
    }
    Ok(match v {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(i64::from(*b)),
        Value::Number(n) => match n.as_i64() {
            Some(i) if kind != Kind::Real => SqlValue::Integer(i),
            _ => SqlValue::Real(n.as_f64().unwrap_or(f64::NAN)),
        },
        Value::String(s) => SqlValue::Text(s.clone()),
        Value::Array(_) | Value::Object(_) => {
            return Err(Error::Validation(format!(
                "non-scalar value {v} for a non-JSON column"
            )))
        }
    })
}

fn from_sql(v: ValueRef<'_>, kind: Kind) -> Result<Value> {
    Ok(match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => match kind {
            Kind::Bool => Value::Bool(i != 0),
            Kind::Real => Value::from(i as f64),
            _ => Value::from(i),
        },
        ValueRef::Real(f) => Value::from(f),
        ValueRef::Text(t) => {
            let s = std::str::from_utf8(t).map_err(|e| Error::Validation(e.to_string()))?;
            if kind == Kind::Json {
                serde_json::from_str(s)?
            } else {
                Value::String(s.to_owned())
            }
        }
        ValueRef::Blob(_) => return Err(Error::Validation("unexpected BLOB value".into())),
    })
}

/// Encodes `v` for the column and decodes it back, so values compare equal to
/// what a later read returns (e.g. `2` in a REAL column becomes `2.0`).
fn encode(v: &Value, kind: Kind) -> Result<(SqlValue, Value)> {
    let sql = to_sql(v, kind)?;
    let canonical = from_sql((&sql).into(), kind)?;
    Ok((sql, canonical))
}

/// Rows of `table` matching `where_sql` (SQL placed after `WHERE`; may end in `ORDER BY`).
pub(crate) fn query_json(
    conn: &Connection,
    table: &str,
    where_sql: &str,
    params: &[&dyn ToSql],
) -> Result<Vec<Value>> {
    let table = known_table(table)?;
    let cols = columns(conn, table)?;
    let list: Vec<String> = cols.iter().map(|c| quote(&c.name)).collect();
    let sql = format!(
        "SELECT {} FROM {} WHERE {where_sql}",
        list.join(", "),
        quote(table)
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut obj = Map::new();
        for (i, c) in cols.iter().enumerate() {
            obj.insert(c.name.clone(), from_sql(row.get_ref(i)?, c.kind)?);
        }
        out.push(Value::Object(obj));
    }
    Ok(out)
}

pub(crate) fn get_json(conn: &Connection, table: &str, id: Id) -> Result<Option<Value>> {
    Ok(query_json(conn, table, "id = ?1", &[&id])?.pop())
}

pub(crate) fn query_rows<R: Row>(
    conn: &Connection,
    where_sql: &str,
    params: &[&dyn ToSql],
) -> Result<Vec<R>> {
    query_json(conn, table_of::<R>(), where_sql, params)?
        .into_iter()
        .map(|v| Ok(serde_json::from_value(v)?))
        .collect()
}

fn get_row<R: Row>(conn: &Connection, id: Id) -> Result<R> {
    let table = table_of::<R>();
    let row = get_json(conn, table, id)?.ok_or_else(|| not_found(table, id))?;
    Ok(serde_json::from_value(row)?)
}

fn not_found(table: &'static str, id: Id) -> Error {
    Error::NotFound {
        kind: table,
        id: id.to_string(),
    }
}

/// An open write: one SQLite transaction and one undo group.
pub struct Tx<'a> {
    tx: rusqlite::Transaction<'a>,
    group_id: Id,
    origin: Origin,
    at: String,
    events: usize,
}

impl Tx<'_> {
    /// Inserts a row; records an event with `field = "*"`, no `old` and `new` = the row.
    pub fn insert<R: Row>(&mut self, r: &R) -> Result<()> {
        self.insert_json(table_of::<R>(), &serde_json::to_value(r)?)
    }

    /// Sets one field of a row; does nothing (and records nothing) if the value is unchanged.
    pub fn update<R: Row>(&mut self, id: Id, field: &str, new: Value) -> Result<()> {
        self.update_field_json(table_of::<R>(), id, field, new)
    }

    /// Deletes a row; records an event whose `old` is the full row.
    pub fn delete<R: Row>(&mut self, id: Id) -> Result<()> {
        self.delete_by_id(table_of::<R>(), id).map(drop)
    }

    pub fn get<R: Row>(&self, id: Id) -> Result<R> {
        get_row(&self.tx, id)
    }

    /// Rows matching `where_sql` (SQL placed after `WHERE`; may end in `ORDER BY`).
    pub fn query<R: Row>(&self, where_sql: &str, params: &[&dyn ToSql]) -> Result<Vec<R>> {
        query_rows(&self.tx, where_sql, params)
    }

    /// Records an event that is not a row change (e.g. `rule_override`).
    pub fn record(
        &mut self,
        table: &str,
        id: Id,
        field: &str,
        old: Value,
        new: Value,
    ) -> Result<()> {
        self.push_event(table, id, field, Some(&old), Some(&new))
    }

    pub(crate) fn insert_json(&mut self, table: &str, row: &Value) -> Result<()> {
        let table = known_table(table)?;
        let obj = row
            .as_object()
            .ok_or_else(|| Error::Validation(format!("{table} row must be a JSON object")))?;
        let id: Id = obj
            .get("id")
            .and_then(Value::as_str)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| Error::Validation(format!("{table} row needs an id")))?;
        let cols = columns(&self.tx, table)?;
        let mut names = Vec::with_capacity(obj.len());
        let mut values = Vec::with_capacity(obj.len());
        let mut canonical = Map::new();
        for (key, v) in obj {
            let col = column(&cols, table, key)?;
            let (sql, value) = encode(v, col.kind)?;
            names.push(quote(key));
            values.push(sql);
            canonical.insert(key.clone(), value);
        }
        let placeholders: Vec<String> = (1..=values.len()).map(|i| format!("?{i}")).collect();
        self.tx.execute(
            &format!(
                "INSERT INTO {} ({}) VALUES ({})",
                quote(table),
                names.join(", "),
                placeholders.join(", ")
            ),
            params_from_iter(values),
        )?;
        self.push_event(table, id, "*", None, Some(&Value::Object(canonical)))
    }

    pub(crate) fn update_field_json(
        &mut self,
        table: &str,
        id: Id,
        field: &str,
        new: Value,
    ) -> Result<()> {
        let table = known_table(table)?;
        if field == "id" {
            return Err(Error::Validation(format!("{table}.id cannot change")));
        }
        let cols = columns(&self.tx, table)?;
        let col = column(&cols, table, field)?;
        let (sql, new) = encode(&new, col.kind)?;
        let old: SqlValue = self
            .tx
            .query_row(
                &format!(
                    "SELECT {} FROM {} WHERE id = ?1",
                    quote(field),
                    quote(table)
                ),
                [id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| not_found(table, id))?;
        let old = from_sql((&old).into(), col.kind)?;
        if old == new {
            return Ok(());
        }
        self.tx.execute(
            &format!(
                "UPDATE {} SET {} = ?1 WHERE id = ?2",
                quote(table),
                quote(field)
            ),
            params![sql, id],
        )?;
        self.push_event(table, id, field, Some(&old), Some(&new))
    }

    /// Deletes a row and returns it as JSON.
    pub(crate) fn delete_by_id(&mut self, table: &str, id: Id) -> Result<Value> {
        let table = known_table(table)?;
        let row = get_json(&self.tx, table, id)?.ok_or_else(|| not_found(table, id))?;
        self.tx
            .execute(&format!("DELETE FROM {} WHERE id = ?1", quote(table)), [id])?;
        self.push_event(table, id, "*", Some(&row), None)?;
        Ok(row)
    }

    fn push_event(
        &mut self,
        table: &str,
        entity_id: Id,
        field: &str,
        old: Option<&Value>,
        new: Option<&Value>,
    ) -> Result<()> {
        let old = old.map(serde_json::to_string).transpose()?;
        let new = new.map(serde_json::to_string).transpose()?;
        self.tx.execute(
            "INSERT INTO events (id, group_id, at, origin, table_name, entity_id, field, old, new)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                Id::new(),
                self.group_id,
                self.at,
                self.origin.as_str(),
                table,
                entity_id,
                field,
                old,
                new
            ],
        )?;
        self.events += 1;
        Ok(())
    }
}

impl Store {
    /// Runs `f` in one transaction and one new undo group. If `f` fails, nothing
    /// is written. A write that records no events leaves no undo group behind.
    pub fn write<T>(&mut self, label: &str, f: impl FnOnce(&mut Tx<'_>) -> Result<T>) -> Result<T> {
        let origin = self.origin;
        let at = Utc::now().to_rfc3339_opts(SecondsFormat::AutoSi, true);
        let group_id = Id::new();
        // IMMEDIATE: take the write lock now, so `seq` is computed under it.
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO undo_groups (group_id, seq, origin, at, label)
             SELECT ?1, COALESCE(MAX(seq), 0) + 1, ?2, ?3, ?4 FROM undo_groups",
            params![group_id, origin.as_str(), at, label],
        )?;
        let mut tx = Tx {
            tx,
            group_id,
            origin,
            at,
            events: 0,
        };
        let out = f(&mut tx)?; // dropping `tx` on error rolls everything back
        if tx.events == 0 {
            tx.tx
                .execute("DELETE FROM undo_groups WHERE group_id = ?1", [group_id])?;
        }
        tx.tx.commit()?;
        Ok(out)
    }

    pub(crate) fn query<R: Row>(&self, where_sql: &str, params: &[&dyn ToSql]) -> Result<Vec<R>> {
        query_rows(&self.conn, where_sql, params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Collection;
    use serde_json::json;

    #[test]
    fn registry_agrees_with_row_types() {
        assert_eq!(Collection::JSON_COLUMNS, json_columns(Collection::TABLE));
    }

    #[test]
    fn values_roundtrip_by_column_kind() {
        let roundtrip = |v: Value, kind| encode(&v, kind).unwrap();
        assert_eq!(
            roundtrip(json!(true), Kind::Bool),
            (SqlValue::Integer(1), json!(true))
        );
        assert_eq!(
            roundtrip(json!(2), Kind::Real),
            (SqlValue::Real(2.0), json!(2.0))
        );
        assert_eq!(
            roundtrip(json!("Default"), Kind::Json),
            (SqlValue::Text("\"Default\"".into()), json!("Default"))
        );
        assert_eq!(
            roundtrip(json!({"a": [1]}), Kind::Json),
            (SqlValue::Text(r#"{"a":[1]}"#.into()), json!({"a": [1]}))
        );
        assert_eq!(
            roundtrip(json!(null), Kind::Plain),
            (SqlValue::Null, json!(null))
        );
        assert_eq!(
            roundtrip(json!(7), Kind::Plain),
            (SqlValue::Integer(7), json!(7))
        );
        assert!(matches!(
            encode(&json!([1]), Kind::Plain),
            Err(Error::Validation(_))
        ));
    }

    #[test]
    fn unknown_tables_and_fields_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path(), Origin::User).unwrap();
        let err = store.write("x", |tx| {
            tx.insert_json("settings", &json!({"id": Id::new()}))
        });
        assert!(matches!(err, Err(Error::Validation(_))));
        let err = store.write("x", |tx| {
            tx.update::<Collection>(Id::new(), "name\" = 1; --", json!("x"))
        });
        assert!(matches!(err, Err(Error::Validation(_))));
        let err = store.write("x", |tx| {
            tx.update::<Collection>(Id::new(), "id", json!("x"))
        });
        assert!(matches!(err, Err(Error::Validation(_))));
    }
}
