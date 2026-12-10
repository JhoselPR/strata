use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::de::DeserializeOwned;

use crate::{Error, Result};

/// Ordered list of migrations. Adding one is a one-line change: append an `include_str!`.
pub(crate) const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_meta.sql"),
    include_str!("../migrations/0002_events_collections.sql"),
    include_str!("../migrations/0003_projects_phases.sql"),
    include_str!("../migrations/0004_tasks.sql"),
    include_str!("../migrations/0005_checklist_deps.sql"),
    include_str!("../migrations/0006_redo.sql"),
    include_str!("../migrations/0007_search.sql"),
    include_str!("../migrations/0008_notes.sql"),
    include_str!("../migrations/0009_indexes.sql"),
    include_str!("../migrations/0010_search.sql"),
];

/// Who is performing operations on the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    User,
    Mcp,
}

impl Origin {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Origin::User => "user",
            Origin::Mcp => "mcp",
        }
    }

    pub(crate) fn parse(s: &str) -> Result<Origin> {
        match s {
            "user" => Ok(Origin::User),
            "mcp" => Ok(Origin::Mcp),
            other => Err(crate::invalid::invalid("origin.unknown", [other])),
        }
    }
}

/// File in the data dir that every open `Store` holds a shared lock on, and that
/// `restore_backup` locks exclusively, so a restore never runs under an open store.
pub(crate) const LOCK_FILE: &str = "strata.lock";

/// Opens (creating it if needed) the data dir's lock file.
pub(crate) fn lock_file(data_dir: &Path) -> Result<File> {
    Ok(OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(data_dir.join(LOCK_FILE))?)
}

pub struct Store {
    pub(crate) conn: Connection,
    data_dir: PathBuf,
    pub(crate) origin: Origin,
    /// Holds the shared lock on `strata.lock` for the store's lifetime (released
    /// when the file is closed, i.e. when the store is dropped).
    _lock: File,
}

impl Store {
    /// Opens (creating and migrating if needed) the store in `data_dir`. Waits
    /// while a restore of that dir is running.
    pub fn open(data_dir: &Path, origin: Origin) -> Result<Store> {
        Self::open_with_locale(data_dir, origin, None)
    }

    /// `open`, storing `locale` (if given) before General's phases are seeded, so a
    /// fresh data folder starts with them in that language.
    pub fn open_with_locale(data_dir: &Path, origin: Origin, locale: Option<crate::Locale>) -> Result<Store> {
        std::fs::create_dir_all(data_dir.join("attachments"))?;
        let lock = lock_file(data_dir)?;
        lock.lock_shared()?;
        let conn = Connection::open(data_dir.join("strata.db"))?;
        conn.busy_timeout(std::time::Duration::from_millis(5000))?;
        enable_wal(&conn)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let mut store = Store {
            conn,
            data_dir: data_dir.to_path_buf(),
            origin,
            _lock: lock,
        };
        store.migrate()?;
        if let Some(locale) = locale {
            crate::model::phase::store_locale(&store.conn, locale)?;
        }
        crate::model::phase::seed_general(&mut store.conn)?;
        Ok(store)
    }

    fn migrate(&mut self) -> Result<()> {
        // IMMEDIATE takes the write lock up front, so a concurrent process
        // (app + MCP server) waits on busy_timeout and then sees the new version.
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current: u32 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if current as usize > MIGRATIONS.len() {
            return Err(Error::UnsupportedFormat(current));
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", i as u32 + 1)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn schema_version(&self) -> Result<u32> {
        Ok(self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    /// `PRAGMA data_version`: changes whenever *another* connection commits to the
    /// file (never for this store's own writes). Poll it to refresh after the MCP
    /// server writes. Read-only.
    pub fn data_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("PRAGMA data_version", [], |r| r.get(0))?)
    }

    /// Reads an integer connection pragma; for tests only (pragmas are per-connection).
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn pragma_i64(&self, name: &str) -> i64 {
        self.conn
            .query_row(&format!("PRAGMA {name}"), [], |r| r.get(0))
            .expect("pragma readable")
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn get_setting<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let raw: Option<String> = self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?;
        raw.map(|s| serde_json::from_str(&s).map_err(Error::from))
            .transpose()
    }

    /// Writes a raw setting with no event and no undo group; for tests only (the
    /// app uses the typed setters, which are recorded and undoable).
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn set_setting<T: serde::Serialize>(&mut self, key: &str, v: &T) -> Result<()> {
        let json = serde_json::to_string(v)?;
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, json],
        )?;
        Ok(())
    }

    pub fn get_ui_state(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM ui_state WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn set_ui_state(&mut self, key: &str, json: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO ui_state (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, json],
        )?;
        Ok(())
    }
}

/// Switching to WAL needs a lock that SQLite may refuse immediately (without
/// consulting busy_timeout) when another process is opening the same fresh file.
fn enable_wal(conn: &Connection) -> Result<()> {
    let mut attempts = 0;
    loop {
        match conn.pragma_update(None, "journal_mode", "WAL") {
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.code == rusqlite::ErrorCode::DatabaseBusy && attempts < 50 =>
            {
                attempts += 1;
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            other => return Ok(other?),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Id, Scope, SearchKind};

    const AT: &str = "2026-12-01T00:00:00.000000Z";
    const GROUP: &str = "01900000-0000-7000-8000-000000000001";
    const EVENT: &str = "01900000-0000-7000-8000-000000000002";
    const COL: &str = "01900000-0000-7000-8000-000000000003";
    const PROJECT: &str = "01900000-0000-7000-8000-000000000004";
    const PHASE: &str = "01900000-0000-7000-8000-000000000005";
    const PERSON: &str = "01900000-0000-7000-8000-000000000006";
    const LABEL: &str = "01900000-0000-7000-8000-000000000007";
    const TASK: &str = "01900000-0000-7000-8000-000000000008";
    const ITEM: &str = "01900000-0000-7000-8000-000000000009";
    const DEP: &str = "01900000-0000-7000-8000-00000000000a";
    const NOTE: &str = "01900000-0000-7000-8000-00000000000b";

    fn id(s: &str) -> Id {
        s.parse().unwrap()
    }

    /// A database as a build with only the first `k` migrations left it, holding
    /// one representative row in every table those migrations created.
    fn old_db(dir: &Path, k: usize) {
        let conn = Connection::open(dir.join("strata.db")).unwrap();
        for sql in &MIGRATIONS[..k] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", k as u32).unwrap();
        let rows: &[(usize, String)] = &[
            (
                1,
                "INSERT INTO settings VALUES ('reminder_hour', '8')".into(),
            ),
            (1, r#"INSERT INTO ui_state VALUES ('k', '{"a":1}')"#.into()),
            (
                2,
                format!(
                    "INSERT INTO undo_groups (group_id, seq, origin, at, label)
                     VALUES ('{GROUP}', 1, 'user', '{AT}', 'Crear colección')"
                ),
            ),
            (
                2,
                format!(
                    "INSERT INTO events VALUES ('{EVENT}', '{GROUP}', '{AT}', 'user',
                     'collections', '{COL}', '*', NULL, '{{\"name\":\"Trabajo\"}}')"
                ),
            ),
            (
                2,
                format!(
                    "INSERT INTO collections VALUES
                     ('{COL}', 'Trabajo', 'folder', '#3B82F6', 1.0, '{AT}')"
                ),
            ),
            (
                3,
                format!(
                    r#"INSERT INTO projects VALUES ('{PROJECT}', '{COL}', 'Cortex', 'CX',
                     'rocket', 1.0, 0, NULL, 'Plataforma',
                     '[{{"title":"Tablero Figma","url":"https://figma.com/x"}}]',
                     '[{{"key":"Contacto","value":"Doctora Pérez"}}]', 'null', 3, '{AT}')"#
                ),
            ),
            (
                3,
                format!(
                    "INSERT INTO phases VALUES
                     ('{PHASE}', '{PROJECT}', 'Por hacer', '#9CA3AF', 1.0, 0, 0, '{{}}')"
                ),
            ),
            (
                4,
                format!("INSERT INTO people VALUES ('{PERSON}', 'Ana', '#FF0000')"),
            ),
            (
                4,
                format!("INSERT INTO labels VALUES ('{LABEL}', '{PROJECT}', 'bug', '#EF4444')"),
            ),
            (
                4,
                format!(
                    r#"INSERT INTO tasks VALUES ('{TASK}', '{PROJECT}', 2, 'Revisar webhook',
                     'con cuidado', '{PHASE}', 1.0, 3, '["{LABEL}"]', '{PERSON}', NULL,
                     '2026-12-10', 0, NULL, '"Default"', NULL, '{AT}', '{AT}')"#
                ),
            ),
            (
                5,
                format!("INSERT INTO checklist_items VALUES ('{ITEM}', '{TASK}', 'paso', 0, 1.0)"),
            ),
            (
                5,
                format!(
                    "INSERT INTO dependencies VALUES
                     ('{DEP}', '{TASK}', 'external', NULL, '', 'proveedor', NULL, 0, 1.0)"
                ),
            ),
            (
                8,
                format!(
                    "INSERT INTO notes VALUES
                     ('{NOTE}', '{PROJECT}', 'Plan de lanzamiento', 'ver [[CX-2]]', 1.0,
                      '{AT}', '{AT}')"
                ),
            ),
        ];
        for (since, sql) in rows {
            if *since <= k {
                conn.execute_batch(sql).unwrap();
            }
        }
    }

    fn hits(store: &Store, q: &str) -> Vec<(SearchKind, Id)> {
        store
            .search(q, 10)
            .unwrap()
            .into_iter()
            .map(|h| (h.kind, h.id))
            .collect()
    }

    #[test]
    fn upgrades_from_every_earlier_version_keep_data() {
        for k in 1..MIGRATIONS.len() {
            let dir = tempfile::tempdir().unwrap();
            old_db(dir.path(), k);
            let mut store = Store::open(dir.path(), Origin::User).unwrap();
            assert_eq!(store.schema_version().unwrap() as usize, MIGRATIONS.len());
            assert_eq!(store.get_setting::<u8>("reminder_hour").unwrap(), Some(8));
            assert_eq!(
                store.get_ui_state("k").unwrap().as_deref(),
                Some(r#"{"a":1}"#)
            );
            assert_eq!(store.phases(Scope::General).unwrap().len(), 3, "v{k}");
            if k >= 2 {
                assert_eq!(store.list_collections().unwrap()[0].name, "Trabajo");
                assert_eq!(store.history(id(COL)).unwrap().len(), 1, "v{k}");
                assert_eq!(
                    hits(&store, "trabajo"),
                    vec![(SearchKind::Collection, id(COL))]
                );
            }
            if k >= 3 {
                let p = store.project(id(PROJECT)).unwrap();
                assert_eq!((p.key.as_str(), p.next_number), ("CX", 3), "v{k}");
                assert_eq!(p.facts[0].value, "Doctora Pérez");
                // Project context is indexed by the rebuild (migration 0010).
                for q in ["cortex", "plataforma", "figma", "perez"] {
                    assert_eq!(
                        hits(&store, q),
                        vec![(SearchKind::Project, p.id)],
                        "v{k} {q}"
                    );
                }
            }
            if k >= 4 {
                let t = store.task_by_display_id("CX-2").unwrap();
                assert_eq!(t.id, id(TASK));
                assert_eq!(t.label_ids, vec![id(LABEL)]);
                assert_eq!(t.assignee_id, Some(id(PERSON)));
                assert_eq!(t.due_date, "2026-12-10".parse().ok());
                assert_eq!(
                    hits(&store, "webhook"),
                    vec![(SearchKind::Task, t.id)],
                    "v{k}"
                );
                // New writes carry on from the stored counter.
                let next = store
                    .create_task(crate::NewTask {
                        scope: Scope::Project(id(PROJECT)),
                        title: "nueva".into(),
                        ..Default::default()
                    })
                    .unwrap();
                assert_eq!(next.number, 3, "v{k}");
                store
                    .update_task(
                        t.id,
                        crate::TaskPatch {
                            title: Some("Revisar webhook de pagos".into()),
                            ..Default::default()
                        },
                    )
                    .unwrap();
                assert_eq!(
                    hits(&store, "pagos"),
                    vec![(SearchKind::Task, t.id)],
                    "v{k}"
                );
                assert_eq!(
                    store.undo().unwrap().as_deref(),
                    Some("task.edit"),
                    "v{k}"
                );
                assert!(hits(&store, "pagos").is_empty(), "v{k}");
            }
            if k >= 5 {
                assert_eq!(store.checklist(id(TASK)).unwrap()[0].text, "paso");
                assert_eq!(store.dependencies(id(TASK)).unwrap().len(), 1, "v{k}");
            }
            if k >= 8 {
                let notes = store.list_notes(Scope::Project(id(PROJECT))).unwrap();
                assert_eq!(notes[0].body_md, "ver [[CX-2]]");
                assert_eq!(
                    hits(&store, "lanzamiento"),
                    vec![(SearchKind::Note, id(NOTE))]
                );
            }
        }
    }
}
