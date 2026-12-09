use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{de::DeserializeOwned, Serialize};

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
            other => Err(Error::Validation(format!("unknown origin: {other}"))),
        }
    }
}

/// File in the data dir that every open `Store` holds a shared lock on, and that
/// `restore_backup` locks exclusively, so a restore never runs under an open store.
pub(crate) const LOCK_FILE: &str = "kanstra.lock";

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
    /// Holds the shared lock on `kanstra.lock` for the store's lifetime (released
    /// when the file is closed, i.e. when the store is dropped).
    _lock: File,
}

impl Store {
    /// Opens (creating and migrating if needed) the store in `data_dir`. Waits
    /// while a restore of that dir is running.
    pub fn open(data_dir: &Path, origin: Origin) -> Result<Store> {
        std::fs::create_dir_all(data_dir.join("attachments"))?;
        let lock = lock_file(data_dir)?;
        lock.lock_shared()?;
        let conn = Connection::open(data_dir.join("kanstra.db"))?;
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

    pub fn set_setting<T: Serialize>(&mut self, key: &str, v: &T) -> Result<()> {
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
