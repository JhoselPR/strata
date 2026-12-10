//! Full-text search (FTS5) over tasks, projects, collections and notes.
//!
//! The index is maintained by the raw write ops in `write.rs` (so undo/redo
//! reindex too), computed from each row's JSON as stored.

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use crate::{Id, Result, Store};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchKind {
    Task,
    Project,
    Collection,
    Note,
}

impl SearchKind {
    fn as_str(self) -> &'static str {
        match self {
            SearchKind::Task => "task",
            SearchKind::Project => "project",
            SearchKind::Collection => "collection",
            SearchKind::Note => "note",
        }
    }

    fn parse(s: &str) -> Result<SearchKind> {
        Ok(match s {
            "task" => SearchKind::Task,
            "project" => SearchKind::Project,
            "collection" => SearchKind::Collection,
            "note" => SearchKind::Note,
            other => return Err(crate::invalid::invalid("search.kind_unknown", [other])),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub kind: SearchKind,
    pub id: Id,
    pub title: String,
    pub snippet: String,
    /// The row itself is archived, or (for a task or note) its project is.
    pub archived: bool,
}

/// What to index for a row of `table`: kind, title and body. A project's body is
/// its context: description, then each link's title and url, then each fact's
/// key and value, one per line (migration 0010 builds the same text in SQL).
pub(crate) fn search_doc(table: &str, row: &Value) -> Option<(SearchKind, String, String)> {
    let text = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    match table {
        "tasks" => Some((SearchKind::Task, text("title"), text("description_md"))),
        "projects" => {
            let mut body = text("description_md");
            let pairs = [("links", "title", "url"), ("facts", "key", "value")];
            for (list, a, b) in pairs {
                let items = row.get(list).and_then(Value::as_array);
                for item in items.into_iter().flatten() {
                    for k in [a, b] {
                        body.push('\n');
                        body.push_str(item.get(k).and_then(Value::as_str).unwrap_or(""));
                    }
                }
            }
            Some((SearchKind::Project, text("name"), body))
        }
        "collections" => Some((SearchKind::Collection, text("name"), String::new())),
        "notes" => Some((SearchKind::Note, text("title"), text("body_md"))),
        _ => None,
    }
}

/// Whether changing `field` of a `table` row changes its search document.
pub(crate) fn is_indexed(table: &str, field: &str) -> bool {
    match table {
        "tasks" => matches!(field, "title" | "description_md"),
        "projects" => matches!(field, "name" | "description_md" | "links" | "facts"),
        "collections" => field == "name",
        "notes" => matches!(field, "title" | "body_md"),
        _ => false,
    }
}

fn kind_of_table(table: &str) -> Option<SearchKind> {
    search_doc(table, &Value::Null).map(|(k, _, _)| k)
}

/// Removes the row's entry (if any) and, when `row` is given, indexes it again.
/// Entries are found by rowid through `search_rowid`, never by scanning.
pub(crate) fn reindex(conn: &Connection, table: &str, id: Id, row: Option<&Value>) -> Result<()> {
    let Some(kind) = kind_of_table(table) else {
        return Ok(());
    };
    let kind = kind.as_str();
    let rowid: Option<i64> = conn
        .prepare_cached("SELECT id FROM search_rowid WHERE kind = ?1 AND entity_id = ?2")?
        .query_row(params![kind, id], |r| r.get(0))
        .optional()?;
    if let Some(rowid) = rowid {
        conn.prepare_cached("DELETE FROM search_index WHERE rowid = ?1")?
            .execute([rowid])?;
    }
    match row.and_then(|r| search_doc(table, r)) {
        Some((_, title, body)) => {
            let rowid = match rowid {
                Some(rowid) => rowid,
                None => {
                    conn.prepare_cached(
                        "INSERT INTO search_rowid (kind, entity_id) VALUES (?1, ?2)",
                    )?
                    .execute(params![kind, id])?;
                    conn.last_insert_rowid()
                }
            };
            conn.prepare_cached(
                "INSERT INTO search_index (rowid, kind, entity_id, title, body)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .execute(params![rowid, kind, id, title, body])?;
        }
        None => {
            if let Some(rowid) = rowid {
                conn.prepare_cached("DELETE FROM search_rowid WHERE id = ?1")?
                    .execute([rowid])?;
            }
        }
    }
    Ok(())
}

/// Every term quoted and prefix-matched; implicit AND. `None` for a blank query.
fn match_expr(query: &str) -> Option<String> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|t| format!("\"{}\"*", t.replace('"', "\"\"")))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

impl Store {
    /// Prefix search ignoring case and accents. Non-archived hits first, then by relevance.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        let Some(expr) = match_expr(query) else {
            return Ok(Vec::new());
        };
        let mut stmt = self.conn.prepare(
            "SELECT search_index.kind, search_index.entity_id, search_index.title,
                    snippet(search_index, -1, '[', ']', '…', 12),
                    CASE search_index.kind
                        WHEN 'task' THEN t.archived_at IS NOT NULL OR tp.archived_at IS NOT NULL
                        WHEN 'project' THEN p.archived_at IS NOT NULL
                        WHEN 'note' THEN np.archived_at IS NOT NULL
                        ELSE 0
                    END AS arch
             FROM search_index
             LEFT JOIN tasks t ON search_index.kind = 'task' AND t.id = search_index.entity_id
             LEFT JOIN projects tp ON tp.id = t.scope
             LEFT JOIN projects p ON search_index.kind = 'project' AND p.id = search_index.entity_id
             LEFT JOIN notes n ON search_index.kind = 'note' AND n.id = search_index.entity_id
             LEFT JOIN projects np ON np.id = n.scope
             WHERE search_index MATCH ?1
             ORDER BY arch, bm25(search_index)
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![expr, limit as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, bool>(4)?,
            ))
        })?;
        rows.map(|row| {
            let (kind, id, title, snippet, archived) = row?;
            Ok(SearchHit {
                kind: SearchKind::parse(&kind)?,
                id: id
                    .parse()
                    .map_err(|_| crate::invalid::invalid("internal", [format!("bad id in index: {id}")]))?,
                title,
                snippet,
                archived,
            })
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::write::get_json;
    use crate::{NewCollection, NewProject, NewTask, Origin, ProjectPatch};
    use serde_json::json;

    /// `is_indexed` must name exactly the fields `search_doc` reads, or a write
    /// would skip a needed reindex (or do a useless one).
    #[test]
    fn is_indexed_matches_search_doc() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path(), Origin::User).unwrap();
        let c = s
            .create_collection(NewCollection {
                name: "C".into(),
                symbol: "folder".into(),
                color: "#3B82F6".into(),
            })
            .unwrap();
        let p = s
            .create_project(NewProject {
                collection_id: c.id,
                name: "P".into(),
                key: "PP".into(),
                symbol: "rocket".into(),
            })
            .unwrap();
        s.update_project(
            p.id,
            ProjectPatch {
                links: Some(vec![crate::Link {
                    title: "a".into(),
                    url: "b".into(),
                }]),
                facts: Some(vec![crate::Fact {
                    key: "c".into(),
                    value: "d".into(),
                }]),
                ..Default::default()
            },
        )
        .unwrap();
        let t = s
            .create_task(NewTask {
                title: "T".into(),
                ..Default::default()
            })
            .unwrap();
        let n = s.create_note(crate::Scope::General, "N").unwrap();
        for (table, id) in [
            ("collections", c.id),
            ("projects", p.id),
            ("tasks", t.id),
            ("notes", n.id),
        ] {
            let row = get_json(&s.conn, table, id).unwrap().unwrap();
            let doc = search_doc(table, &row);
            for field in row.as_object().unwrap().keys() {
                let mut changed = row.clone();
                changed[field] = match &row[field] {
                    Value::Array(_) => {
                        json!([{"title": "x", "url": "x", "key": "x", "value": "x"}])
                    }
                    _ => json!("otro valor"),
                };
                let differs = search_doc(table, &changed) != doc;
                assert_eq!(is_indexed(table, field), differs, "{table}.{field}");
            }
        }
    }
}
