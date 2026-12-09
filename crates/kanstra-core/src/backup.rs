//! Daily backups (`VACUUM INTO` + attachments copy), pruning and restore.
//! Restoring never destroys current data: it is moved to `pre-restore-*`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OpenFlags};
use serde_json::json;

use crate::db::MIGRATIONS;
use crate::{Error, Result, Store};

const BACKUP_DIR_KEY: &str = "backup_dir";
const PREFIX: &str = "kanstra-";
const RECENT: usize = 30;
const WEEKS: usize = 12;
const DB_FILES: [&str; 3] = ["kanstra.db", "kanstra.db-wal", "kanstra.db-shm"];

fn backup_name(date: NaiveDate) -> String {
    format!("{PREFIX}{}", date.format("%Y-%m-%d"))
}

/// Date of a directory name exactly shaped `kanstra-YYYY-MM-DD`.
fn parse_backup_name(name: &str) -> Option<NaiveDate> {
    let rest = name.strip_prefix(PREFIX)?;
    let b = rest.as_bytes();
    let shaped = b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        });
    if !shaped {
        return None;
    }
    NaiveDate::parse_from_str(rest, "%Y-%m-%d").ok()
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn remove_stale_partials(dest: &Path) -> Result<()> {
    for entry in fs::read_dir(dest)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') && name.ends_with(".partial") && entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

impl Store {
    /// Directory where the app stores backups, if the user chose one.
    pub fn backup_dir(&self) -> Result<Option<String>> {
        Ok(self
            .get_setting::<Option<String>>(BACKUP_DIR_KEY)?
            .flatten())
    }

    pub fn set_backup_dir(&mut self, dir: Option<String>) -> Result<()> {
        self.set_recorded_setting("Cambiar carpeta de backups", BACKUP_DIR_KEY, json!(dir))
    }

    /// Creates `dest/kanstra-YYYY-MM-DD/` unless it already exists, then prunes.
    pub fn run_backup_if_due(&mut self, dest: &Path, today: NaiveDate) -> Result<Option<PathBuf>> {
        fs::create_dir_all(dest)?;
        let final_dir = dest.join(backup_name(today));
        if final_dir.exists() {
            return Ok(None);
        }
        remove_stale_partials(dest)?;
        let partial = dest.join(format!(".{}.partial", backup_name(today)));
        let built = self.build_backup(&partial);
        if let Err(e) = built {
            let _ = fs::remove_dir_all(&partial);
            return Err(e);
        }
        if let Err(e) = fs::rename(&partial, &final_dir) {
            let _ = fs::remove_dir_all(&partial);
            return Err(e.into());
        }
        prune_backups(dest, today)?;
        Ok(Some(final_dir))
    }

    fn build_backup(&self, partial: &Path) -> Result<()> {
        fs::create_dir_all(partial)?;
        let db = partial.join("kanstra.db");
        let db = db
            .to_str()
            .ok_or_else(|| Error::Validation("backup path is not valid UTF-8".into()))?;
        self.conn.execute("VACUUM INTO ?1", [db])?;
        let attachments = self.data_dir().join("attachments");
        if attachments.is_dir() {
            copy_dir(&attachments, &partial.join("attachments"))?;
        } else {
            fs::create_dir_all(partial.join("attachments"))?;
        }
        Ok(())
    }

    /// Replaces the data in `data_dir` with `backup_dir`. Call with the store closed.
    /// The current data is moved to `data_dir/pre-restore-{timestamp}/`.
    pub fn restore_backup(backup_dir: &Path, data_dir: &Path) -> Result<()> {
        validate_backup(backup_dir)?;
        fs::create_dir_all(data_dir)?;
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%3f").to_string();
        let mut aside = data_dir.join(format!("pre-restore-{stamp}"));
        let mut n = 1;
        while aside.exists() {
            aside = data_dir.join(format!("pre-restore-{stamp}-{n}"));
            n += 1;
        }
        fs::create_dir(&aside)?;

        let mut moved: Vec<&str> = vec![];
        let result = (|| -> Result<()> {
            for name in DB_FILES.iter().copied().chain(["attachments"]) {
                let from = data_dir.join(name);
                if from.exists() {
                    fs::rename(&from, aside.join(name))?;
                    moved.push(name);
                }
            }
            fs::copy(backup_dir.join("kanstra.db"), data_dir.join("kanstra.db"))?;
            let att = backup_dir.join("attachments");
            if att.is_dir() {
                copy_dir(&att, &data_dir.join("attachments"))?;
            }
            Ok(())
        })();
        if let Err(e) = result {
            // Put the previous data back exactly as it was.
            for name in DB_FILES.iter().copied().chain(["attachments"]) {
                let p = data_dir.join(name);
                if p.is_dir() {
                    let _ = fs::remove_dir_all(&p);
                } else if p.exists() {
                    let _ = fs::remove_file(&p);
                }
            }
            for name in moved {
                let _ = fs::rename(aside.join(name), data_dir.join(name));
            }
            let _ = fs::remove_dir(&aside);
            return Err(e);
        }
        Ok(())
    }
}

/// The backup must open, pass `integrity_check` and not be newer than this build.
fn validate_backup(backup_dir: &Path) -> Result<()> {
    let db = backup_dir.join("kanstra.db");
    if !db.is_file() {
        return Err(Error::Validation(format!(
            "no kanstra.db in backup: {}",
            backup_dir.display()
        )));
    }
    let conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let check: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if check != "ok" {
        return Err(Error::Validation(format!("backup is corrupt: {check}")));
    }
    let version: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version as usize > MIGRATIONS.len() {
        return Err(Error::UnsupportedFormat(version));
    }
    Ok(())
}

/// Deletes old backups in `dest` and returns what it deleted. Keeps the 30 most
/// recent plus the newest of each of the 12 most recent ISO weeks with backups.
/// Only dirs named exactly `kanstra-YYYY-MM-DD` (valid date, not after `today`)
/// are considered; anything else is left alone.
pub fn prune_backups(dest: &Path, today: NaiveDate) -> Result<Vec<PathBuf>> {
    let mut found: Vec<(NaiveDate, PathBuf)> = vec![];
    for entry in fs::read_dir(dest)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name();
        if let Some(date) = name.to_str().and_then(parse_backup_name) {
            if date <= today {
                found.push((date, entry.path()));
            }
        }
    }
    found.sort_by_key(|a| std::cmp::Reverse(a.0)); // newest first

    let mut keep: BTreeSet<NaiveDate> = found.iter().take(RECENT).map(|(d, _)| *d).collect();
    let mut weeks: Vec<(i32, u32)> = vec![];
    for (date, _) in &found {
        let w = date.iso_week();
        let key = (w.year(), w.week());
        if !weeks.contains(&key) {
            if weeks.len() == WEEKS {
                break;
            }
            weeks.push(key);
            keep.insert(*date);
        }
    }

    let mut removed = vec![];
    for (date, path) in found {
        if !keep.contains(&date) {
            fs::remove_dir_all(&path)?;
            removed.push(path);
        }
    }
    Ok(removed)
}
