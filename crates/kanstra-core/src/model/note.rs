//! Markdown notes per space, `[[KEY-n]]` task links and image attachments.

use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::model::{ensure_writable, non_empty, sort_at};
use crate::{ts, Error, Id, Result, Row, Scope, Store, Tx};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: Id,
    pub scope: Scope,
    pub title: String,
    pub body_md: String,
    pub sort: f64,
    #[serde(with = "crate::ts")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "crate::ts")]
    pub updated_at: DateTime<Utc>,
}

impl Row for Note {
    const TABLE: &'static str = "notes";
    const JSON_COLUMNS: &'static [&'static str] = &[];
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NotePatch {
    pub title: Option<String>,
    pub body_md: Option<String>,
}

const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "heic"];

fn note_in(tx: &Tx<'_>, id: Id) -> Result<Note> {
    let note = tx.get::<Note>(id)?;
    ensure_writable(tx, note.scope)?;
    Ok(note)
}

impl Store {
    pub fn note(&self, id: Id) -> Result<Note> {
        self.query::<Note>("id = ?1", &[&id])?
            .pop()
            .ok_or_else(|| Error::NotFound {
                kind: Note::TABLE,
                id: id.to_string(),
            })
    }

    pub fn create_note(&mut self, scope: Scope, title: &str) -> Result<Note> {
        let title = non_empty("title", title)?;
        self.write("Crear nota", |tx| {
            ensure_writable(tx, scope)?;
            let sorts: Vec<f64> = tx
                .query::<Note>("scope = ?1 ORDER BY sort, id", &[&scope.to_string()])?
                .iter()
                .map(|n| n.sort)
                .collect();
            let now = ts::now();
            let note = Note {
                id: Id::new(),
                scope,
                title,
                body_md: String::new(),
                sort: sort_at(&sorts, sorts.len()),
                created_at: now,
                updated_at: now,
            };
            tx.insert(&note)?;
            Ok(note)
        })
    }

    /// Applies the patch; `updated_at` moves only if something actually changed.
    pub fn update_note(&mut self, id: Id, patch: NotePatch) -> Result<Note> {
        let title = patch
            .title
            .as_deref()
            .map(|t| non_empty("title", t))
            .transpose()?;
        self.write("Editar nota", |tx| {
            let note = note_in(tx, id)?;
            let mut changed = false;
            if let Some(title) = title.filter(|t| *t != note.title) {
                tx.update::<Note>(id, "title", json!(title))?;
                changed = true;
            }
            if let Some(body) = patch.body_md.filter(|b| *b != note.body_md) {
                tx.update::<Note>(id, "body_md", json!(body))?;
                changed = true;
            }
            if changed {
                tx.update::<Note>(id, "updated_at", json!(ts::format(&ts::now())))?;
            }
            tx.get(id)
        })
    }

    /// Permanent delete; the event keeps the whole row, so it can be undone.
    pub fn delete_note(&mut self, id: Id) -> Result<()> {
        self.write("Borrar nota", |tx| {
            note_in(tx, id)?;
            tx.delete::<Note>(id)
        })
    }

    pub fn list_notes(&self, scope: Scope) -> Result<Vec<Note>> {
        self.query("scope = ?1 ORDER BY sort, id", &[&scope.to_string()])
    }

    /// Copies `bytes` to `attachments/{id}.{ext}` (extension case-insensitive,
    /// stored lowercase) and returns that relative path.
    pub fn import_attachment(&mut self, bytes: &[u8], ext: &str) -> Result<String> {
        let ext = ext.trim().to_ascii_lowercase();
        if !EXTENSIONS.contains(&ext.as_str()) {
            return Err(Error::Validation(format!("extension not allowed: {ext}")));
        }
        let id = Id::new();
        let rel = format!("attachments/{id}.{ext}");
        let dir = self.data_dir().join("attachments");
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!(".{id}.tmp"));
        let result = std::fs::write(&tmp, bytes)
            .and_then(|()| std::fs::rename(&tmp, self.data_dir().join(&rel)));
        if let Err(e) = result {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        Ok(rel)
    }

    /// Absolute path of a relative attachment path; rejects anything that is not
    /// plainly `attachments/<name>` (absolute paths, `..`, other folders).
    pub fn attachment_path(&self, rel: &str) -> Result<PathBuf> {
        let bad = || Error::Validation(format!("invalid attachment path: {rel}"));
        let comps: Vec<Component<'_>> = Path::new(rel).components().collect();
        let plain = comps.iter().all(|c| matches!(c, Component::Normal(_)));
        let inside = comps.len() >= 2 && comps[0].as_os_str() == "attachments";
        if rel.contains('\\') || !plain || !inside {
            return Err(bad());
        }
        Ok(self.data_dir().join(rel))
    }
}

/// Task ids written as `[[ABC-12]]` (2-4 letters, dash, digits), in order of
/// appearance, as written; repeats are listed once.
pub fn extract_task_links(md: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for span in task_link_spans(md) {
        let id = &md[span];
        if !out.iter().any(|x| x == id) {
            out.push(id.to_owned());
        }
    }
    out
}

/// Byte ranges of every `ABC-12` written inside `[[...]]` (brackets excluded),
/// in order, repeats included.
pub(crate) fn task_link_spans(md: &str) -> Vec<std::ops::Range<usize>> {
    let b = md.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < b.len() {
        if b[i] == b'[' && b[i + 1] == b'[' {
            let start = i + 2;
            let mut j = start;
            while j < b.len() && b[j].is_ascii_alphabetic() {
                j += 1;
            }
            let letters = j - start;
            if (2..=4).contains(&letters) && b.get(j) == Some(&b'-') {
                let digits = j + 1;
                let mut k = digits;
                while k < b.len() && b[k].is_ascii_digit() {
                    k += 1;
                }
                if k > digits && b[k..].starts_with(b"]]") {
                    out.push(start..k);
                    i = k + 2;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}
