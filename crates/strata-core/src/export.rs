//! JSON export and import: the user's portable copy of their data.
//!
//! An export is one JSON document (`strata-export-YYYY-MM-DD.json`) or, with
//! attachments, a zip holding `export.json` and `attachments/`. History is not
//! exported. Import validates the whole file before writing anything, gives
//! every row a new id and inserts everything in one write (one undo step).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::model::note::task_link_spans;
use crate::model::project::validate_key;
use crate::model::task::{next_number, validate_date_range, GENERAL_COUNTER, GENERAL_KEY};
use crate::model::theme::{check_theme_values, general_theme_in, set_general_theme_in};
use crate::model::{non_empty, validate_color};
use crate::text::normalize;
use crate::{
    ts, Background, ChecklistItem, Collection, Dependency, DependencyKind, Error, Id, Label, Note,
    Person, Phase, Project, Result, Scope, Store, Task, Theme, Tx,
};

const FORMAT: &str = "strata";
const VERSION: u64 = 1;
const ZIP_JSON: &str = "export.json";
const ATTACHMENTS: &str = "attachments";
const LETTERS: std::ops::RangeInclusive<char> = 'A'..='Z';

/// What `export` writes: everything, or one project with what it references.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportScope {
    All,
    Project(Id),
}

/// What `import` added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportReport {
    pub projects: u32,
    pub tasks: u32,
    pub notes: u32,
}

#[derive(Debug, Serialize, Deserialize)]
struct Document {
    format: String,
    version: u64,
    #[serde(with = "crate::ts")]
    exported_at: DateTime<Utc>,
    collections: Vec<Collection>,
    projects: Vec<Project>,
    phases: Vec<Phase>,
    labels: Vec<Label>,
    people: Vec<Person>,
    tasks: Vec<Task>,
    checklist_items: Vec<ChecklistItem>,
    dependencies: Vec<Dependency>,
    notes: Vec<Note>,
    general: General,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct General {
    theme: Option<Theme>,
}

fn invalid(msg: impl Into<String>) -> Error {
    crate::invalid::invalid("export.invalid", [msg.into()])
}

fn zip_err(e: zip::result::ZipError) -> Error {
    Error::Zip(e.to_string())
}

impl Store {
    /// Writes an export of `scope` into `dest_dir` and returns its path. Archived
    /// data is included; history is not. A same-day name gets `-2`, `-3`, ….
    pub fn export(
        &self,
        scope: ExportScope,
        dest_dir: &Path,
        with_attachments: bool,
    ) -> Result<PathBuf> {
        let doc = self.export_document(scope)?;
        let json = serde_json::to_vec_pretty(&doc)?;
        fs::create_dir_all(dest_dir)?;
        let tmp = dest_dir.join(format!(".strata-export-{}.tmp", Id::new()));
        let result = (|| {
            if with_attachments {
                let files = self.attachments_for(scope, &json)?;
                write_zip(&tmp, &json, &files)?;
            } else {
                let mut out = File::create(&tmp)?;
                out.write_all(&json)?;
                out.sync_all()?;
            }
            let ext = if with_attachments { "zip" } else { "json" };
            let dest = free_name(dest_dir, ext);
            fs::rename(&tmp, &dest)?;
            Ok(dest)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result
    }

    /// Reads every table inside ONE read transaction, so the document is a
    /// consistent snapshot even while another process writes.
    fn export_document(&self, scope: ExportScope) -> Result<Document> {
        // DEFERRED: the snapshot starts at the first read; dropping it rolls back
        // (nothing was written).
        let _snapshot = self.conn.unchecked_transaction()?;
        let mut doc = Document {
            format: FORMAT.into(),
            version: VERSION,
            exported_at: ts::now(),
            collections: Vec::new(),
            projects: Vec::new(),
            phases: Vec::new(),
            labels: Vec::new(),
            people: Vec::new(),
            tasks: Vec::new(),
            checklist_items: Vec::new(),
            dependencies: Vec::new(),
            notes: Vec::new(),
            general: General::default(),
        };
        match scope {
            ExportScope::All => {
                doc.collections = self.query("1 ORDER BY sort, id", &[])?;
                #[cfg(test)]
                tests::between_reads();
                doc.projects = self.query("1 ORDER BY sort, id", &[])?;
                doc.phases = self.query("1 ORDER BY scope, sort, id", &[])?;
                doc.labels = self.query("1 ORDER BY scope, id", &[])?;
                doc.people = self.query("1 ORDER BY id", &[])?;
                doc.tasks = self.query("1 ORDER BY scope, number", &[])?;
                doc.checklist_items = self.query("1 ORDER BY task_id, sort, id", &[])?;
                doc.dependencies = self.query("1 ORDER BY task_id, sort, id", &[])?;
                doc.notes = self.query("1 ORDER BY scope, sort, id", &[])?;
                doc.general.theme = self.get_setting(crate::model::theme::GENERAL_KEY)?;
            }
            ExportScope::Project(id) => {
                let project = self.project(id)?;
                let scope = Scope::Project(id).to_string();
                let in_scope = "task_id IN (SELECT id FROM tasks WHERE scope = ?1) \
                                ORDER BY task_id, sort, id";
                doc.collections = self.query("id = ?1", &[&project.collection_id])?;
                doc.phases = self.query("scope = ?1 ORDER BY sort, id", &[&scope])?;
                doc.labels = self.query("scope = ?1 ORDER BY id", &[&scope])?;
                doc.tasks = self.query("scope = ?1 ORDER BY number", &[&scope])?;
                doc.checklist_items = self.query(in_scope, &[&scope])?;
                doc.dependencies = self.query(in_scope, &[&scope])?;
                doc.notes = self.query("scope = ?1 ORDER BY sort, id", &[&scope])?;
                let people: BTreeSet<Id> = doc
                    .tasks
                    .iter()
                    .filter_map(|t| t.assignee_id)
                    .chain(doc.dependencies.iter().filter_map(|d| d.person_id))
                    .collect();
                for person in people {
                    doc.people
                        .extend(self.query::<Person>("id = ?1", &[&person])?);
                }
                doc.projects = vec![project];
            }
        }
        Ok(doc)
    }

    /// Attachment files to put in the zip: all of them, or for one project those
    /// whose file name appears in its exported JSON (notes, descriptions, theme).
    fn attachments_for(&self, scope: ExportScope, json: &[u8]) -> Result<Vec<(String, PathBuf)>> {
        let dir = self.data_dir().join(ATTACHMENTS);
        let text = String::from_utf8_lossy(json);
        let mut out = Vec::new();
        if !dir.is_dir() {
            return Ok(out);
        }
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') || !entry.file_type()?.is_file() {
                continue;
            }
            if scope == ExportScope::All || text.contains(&name) {
                out.push((name, entry.path()));
            }
        }
        out.sort();
        Ok(out)
    }

    /// Imports an export (`.json` or `.zip`) as new data, in one write. Nothing is
    /// written if the file is invalid: another `format` or a malformed or
    /// inconsistent document gives `Validation`, a newer `version` gives
    /// `UnsupportedFormat`.
    pub fn import(&mut self, path: &Path) -> Result<ImportReport> {
        let mut file = File::open(path)?;
        let mut head = Vec::new();
        (&mut file).take(2).read_to_end(&mut head)?;
        file.seek(SeekFrom::Start(0))?;
        let (mut doc, mut archive) = if head == b"PK" {
            let mut archive = zip::ZipArchive::new(file).map_err(zip_err)?;
            let json = read_zip_json(&mut archive)?;
            (parse(&json)?, Some(archive))
        } else {
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            (parse(&bytes)?, None)
        };
        check(&mut doc)?;

        let copied = match archive.as_mut() {
            Some(archive) => self.copy_attachments(archive)?,
            None => Vec::new(),
        };
        for p in &mut doc.projects {
            self.drop_missing_image(&mut p.theme);
        }
        self.drop_missing_image(&mut doc.general.theme);
        let result = self.write("data.import", |tx| apply(tx, doc));
        if result.is_err() {
            for path in copied {
                let _ = fs::remove_file(path);
            }
        }
        result
    }

    /// Copies the zip's attachments that do not exist yet; returns the new files.
    fn copy_attachments(&self, archive: &mut zip::ZipArchive<File>) -> Result<Vec<PathBuf>> {
        let dir = self.data_dir().join(ATTACHMENTS);
        fs::create_dir_all(&dir)?;
        let mut copied = Vec::new();
        let result = (|| {
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i).map_err(zip_err)?;
                let name = entry.name().map_err(zip_err)?.into_owned();
                let Some(file_name) = attachment_name(&name) else {
                    continue;
                };
                let target = dir.join(file_name);
                if target.exists() {
                    continue;
                }
                let tmp = dir.join(format!(".{}.tmp", Id::new()));
                // Durable before the import's write commits rows that point at it.
                let written = File::create(&tmp)
                    .and_then(|mut out| {
                        io::copy(&mut entry, &mut out)?;
                        out.flush()?;
                        out.sync_all()
                    })
                    .and_then(|()| fs::rename(&tmp, &target));
                if let Err(e) = written {
                    let _ = fs::remove_file(&tmp);
                    return Err(e.into());
                }
                copied.push(target);
            }
            if !copied.is_empty() {
                // The renames too: sync the directory entries.
                File::open(&dir)?.sync_all()?;
            }
            Ok(())
        })();
        match result {
            Ok(()) => Ok(copied),
            Err(e) => {
                for path in copied {
                    let _ = fs::remove_file(path);
                }
                Err(e)
            }
        }
    }

    /// A background image whose file is not there becomes `Background::None`.
    fn drop_missing_image(&self, theme: &mut Option<Theme>) {
        if let Some(theme) = theme {
            if let Background::Image(rel) = &theme.background {
                let exists = self.attachment_path(rel).is_ok_and(|p| p.is_file());
                if !exists {
                    theme.background = Background::None;
                }
            }
        }
    }
}

/// `dest_dir/strata-export-YYYY-MM-DD.ext`, or `-2`, `-3`, … if taken.
fn free_name(dest_dir: &Path, ext: &str) -> PathBuf {
    let base = format!(
        "strata-export-{}",
        chrono::Local::now().date_naive().format("%Y-%m-%d")
    );
    let mut n = 1;
    loop {
        let name = match n {
            1 => format!("{base}.{ext}"),
            _ => format!("{base}-{n}.{ext}"),
        };
        let path = dest_dir.join(name);
        if !path.exists() {
            return path;
        }
        n += 1;
    }
}

fn write_zip(path: &Path, json: &[u8], files: &[(String, PathBuf)]) -> Result<()> {
    use zip::write::SimpleFileOptions;
    let mut w = zip::ZipWriter::new(File::create(path)?);
    let deflated = SimpleFileOptions::default();
    // Images are already compressed.
    let stored = deflated.compression_method(zip::CompressionMethod::Stored);
    w.start_file(ZIP_JSON, deflated).map_err(zip_err)?;
    w.write_all(json)?;
    for (name, source) in files {
        w.start_file(format!("{ATTACHMENTS}/{name}"), stored)
            .map_err(zip_err)?;
        io::copy(&mut File::open(source)?, &mut w)?;
    }
    w.finish().map_err(zip_err)?.sync_all()?;
    Ok(())
}

/// The file name of an `attachments/<name>` entry: one plain, non-hidden name.
fn attachment_name(entry: &str) -> Option<&str> {
    let name = entry.strip_prefix(ATTACHMENTS)?.strip_prefix('/')?;
    let plain =
        !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', '\0', ':']);
    plain.then_some(name)
}

/// Checks every entry name, then returns `export.json`. Only `export.json`,
/// `attachments/` and plain files directly inside it are allowed.
fn read_zip_json(archive: &mut zip::ZipArchive<File>) -> Result<Vec<u8>> {
    let mut json = None;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(zip_err)?;
        let name = entry.name().map_err(zip_err)?.into_owned();
        let unexpected = || invalid(format!("unexpected entry in export: {name}"));
        if entry.is_symlink() {
            return Err(unexpected());
        }
        if name == ZIP_JSON && !entry.is_dir() {
            if json.is_some() {
                return Err(unexpected());
            }
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes)?;
            json = Some(bytes);
        } else {
            let attachments_dir = entry.is_dir() && name == format!("{ATTACHMENTS}/");
            let attachment = !entry.is_dir() && attachment_name(&name).is_some();
            if !attachments_dir && !attachment {
                return Err(unexpected());
            }
        }
    }
    json.ok_or_else(|| invalid(format!("{ZIP_JSON} missing from the zip")))
}

/// Parses a document: `format` first, then `version`, then the whole shape.
fn parse(bytes: &[u8]) -> Result<Document> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| invalid(format!("not valid JSON: {e}")))?;
    if value.get("format").and_then(|f| f.as_str()) != Some(FORMAT) {
        return Err(invalid("not a Strata export"));
    }
    let version = value
        .get("version")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| invalid("export version missing"))?;
    if version > VERSION {
        return Err(Error::UnsupportedFormat(
            u32::try_from(version).unwrap_or(u32::MAX),
        ));
    }
    if version < VERSION {
        return Err(invalid(format!("unknown export version {version}")));
    }
    serde_json::from_value(value).map_err(|e| invalid(format!("invalid export: {e}")))
}

fn unique_ids<'a>(table: &str, ids: impl Iterator<Item = &'a Id>) -> Result<HashSet<Id>> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(*id) {
            return Err(invalid(format!("duplicate id in {table}: {id}")));
        }
    }
    Ok(seen)
}

/// Validates the document as a whole, so the write never meets a dangling
/// reference. Project keys are normalized to uppercase.
fn check(doc: &mut Document) -> Result<()> {
    unique_ids("collections", doc.collections.iter().map(|c| &c.id))?;
    unique_ids("labels", doc.labels.iter().map(|l| &l.id))?;
    unique_ids("checklist_items", doc.checklist_items.iter().map(|c| &c.id))?;
    unique_ids("dependencies", doc.dependencies.iter().map(|d| &d.id))?;
    unique_ids("notes", doc.notes.iter().map(|n| &n.id))?;
    let people = unique_ids("people", doc.people.iter().map(|p| &p.id))?;
    let projects = unique_ids("projects", doc.projects.iter().map(|p| &p.id))?;
    unique_ids("phases", doc.phases.iter().map(|p| &p.id))?;
    unique_ids("tasks", doc.tasks.iter().map(|t| &t.id))?;

    for c in &doc.collections {
        non_empty("collection name", &c.name)?;
        validate_color(&c.color)?;
    }
    for p in &doc.people {
        non_empty("person name", &p.name)?;
        validate_color(&p.color)?;
    }
    let collections: HashSet<Id> = doc.collections.iter().map(|c| c.id).collect();
    let mut keys = HashSet::new();
    for p in &mut doc.projects {
        non_empty("project name", &p.name)?;
        p.key = validate_key(&p.key).map_err(|_| invalid(format!("invalid key: {}", p.key)))?;
        if !keys.insert(p.key.clone()) {
            return Err(invalid(format!("duplicate project key: {}", p.key)));
        }
        if !collections.contains(&p.collection_id) {
            return Err(invalid(format!("project {} has no collection", p.key)));
        }
        if let Some(theme) = &p.theme {
            check_theme_values(theme)?;
        }
    }
    if let Some(theme) = &doc.general.theme {
        check_theme_values(theme)?;
    }
    let scope_ok = |s: Scope| match s {
        Scope::General => true,
        Scope::Project(id) => projects.contains(&id),
    };
    let bad_scope = |what: &str, id: Id| invalid(format!("{what} {id} has an unknown scope"));

    let phase_scope: HashMap<Id, Scope> = doc.phases.iter().map(|p| (p.id, p.scope)).collect();
    for p in &doc.phases {
        if !scope_ok(p.scope) {
            return Err(bad_scope("phase", p.id));
        }
        non_empty("phase name", &p.name)?;
        validate_color(&p.color)?;
        for from in &p.rules.only_from {
            if *from == p.id || phase_scope.get(from) != Some(&p.scope) {
                return Err(invalid(format!("phase {} has an invalid only_from", p.id)));
            }
        }
    }
    for p in &doc.projects {
        if !doc.phases.iter().any(|ph| ph.scope == Scope::Project(p.id)) {
            return Err(invalid(format!("project {} has no phases", p.key)));
        }
    }
    let label_scope: HashMap<Id, Scope> = doc.labels.iter().map(|l| (l.id, l.scope)).collect();
    for l in &doc.labels {
        if !scope_ok(l.scope) {
            return Err(bad_scope("label", l.id));
        }
        non_empty("label name", &l.name)?;
        validate_color(&l.color)?;
    }

    let task_scope: HashMap<Id, Scope> = doc.tasks.iter().map(|t| (t.id, t.scope)).collect();
    let mut numbers = HashSet::new();
    for t in &doc.tasks {
        let broken = |what: &str| invalid(format!("task {} has an unknown {what}", t.id));
        if !scope_ok(t.scope) {
            return Err(bad_scope("task", t.id));
        }
        non_empty("task title", &t.title)?;
        if t.number == 0 || !numbers.insert((t.scope, t.number)) {
            return Err(invalid(format!("task {} has a duplicate number", t.id)));
        }
        if phase_scope.get(&t.phase_id) != Some(&t.scope) {
            return Err(broken("phase"));
        }
        if t.label_ids
            .iter()
            .any(|l| label_scope.get(l) != Some(&t.scope))
        {
            return Err(broken("label"));
        }
        if t.assignee_id.is_some_and(|p| !people.contains(&p)) {
            return Err(broken("assignee"));
        }
        validate_date_range("start_date", t.start_date)?;
        validate_date_range("due_date", t.due_date)?;
    }
    for c in &doc.checklist_items {
        if !task_scope.contains_key(&c.task_id) {
            return Err(invalid(format!("checklist item {} has no task", c.id)));
        }
    }
    for d in &doc.dependencies {
        let broken = || invalid(format!("dependency {} is inconsistent", d.id));
        let owner = task_scope.get(&d.task_id).ok_or_else(broken)?;
        if d.person_id.is_some_and(|p| !people.contains(&p)) {
            return Err(broken());
        }
        if let Some(target) = d.target_task_id {
            if target == d.task_id || task_scope.get(&target) != Some(owner) {
                return Err(broken());
            }
        }
        let complete = match d.kind {
            DependencyKind::Person => d.person_id.is_some(),
            DependencyKind::Task => d.target_task_id.is_some(),
            DependencyKind::External => true,
        };
        if !complete {
            return Err(broken());
        }
    }
    for n in &doc.notes {
        if !scope_ok(n.scope) {
            return Err(bad_scope("note", n.id));
        }
        non_empty("note title", &n.title)?;
    }
    Ok(())
}

/// The key itself if free, else the key plus one letter, then plus two, while
/// it fits in 4 characters (`CX` → `CXA` … `CXZ`, `CXAA` … `CXZZ`).
fn free_key(key: &str, taken: &HashSet<String>) -> Result<String> {
    let free = |k: &str| !taken.contains(k) && k != GENERAL_KEY;
    let one = LETTERS.map(|a| format!("{key}{a}"));
    let two = LETTERS.flat_map(|a| LETTERS.map(move |b| format!("{key}{a}{b}")));
    std::iter::once(key.to_owned())
        .chain(one)
        .chain(two)
        .take_while(|k| k.len() <= 4)
        .find(|k| free(k))
        .ok_or_else(|| invalid(format!("no free key for project {key}")))
}

/// How imported links are re-pointed: imported projects' keys map to their new
/// key for every number; General's numbers map one by one.
#[derive(Debug, Default)]
struct LinkMap {
    /// Old (uppercase) key of each imported project → its key in this store.
    keys: HashMap<String, String>,
    /// General number in the file → its new General number.
    general: HashMap<u32, u32>,
}

impl LinkMap {
    fn new_id(&self, key: &str, number: u32) -> Option<String> {
        let key = key.to_ascii_uppercase();
        if key == GENERAL_KEY {
            let n = self.general.get(&number)?;
            return Some(format!("{GENERAL_KEY}-{n}"));
        }
        let new = self.keys.get(&key)?;
        Some(format!("{new}-{number}"))
    }
}

/// Rewrites `[[KEY-n]]` links per `map`; others are left as written.
fn rewrite_links(md: &str, map: &LinkMap) -> String {
    let mut out = String::with_capacity(md.len());
    let mut last = 0;
    for span in task_link_spans(md) {
        let Some((key, number)) = md[span.clone()].split_once('-') else {
            continue;
        };
        let Ok(number) = number.parse::<u32>() else {
            continue;
        };
        if let Some(new) = map.new_id(key, number) {
            out.push_str(&md[last..span.start]);
            out.push_str(&new);
            last = span.end;
        }
    }
    out.push_str(&md[last..]);
    out
}

/// Id of a row matched by name among `existing`, else `None`.
fn by_name<'a, T>(existing: &'a [T], name: &str, of: impl Fn(&T) -> &str) -> Option<&'a T> {
    let wanted = normalize(name);
    existing.iter().find(|e| normalize(of(e)) == wanted)
}

fn sorted_by<T>(rows: &[T], key: impl Fn(&T) -> f64) -> Vec<&T> {
    let mut v: Vec<&T> = rows.iter().collect();
    v.sort_by(|a, b| key(a).total_cmp(&key(b)));
    v
}

/// The import itself, inside its write. `doc` has passed `check`.
fn apply(tx: &mut Tx<'_>, doc: Document) -> Result<ImportReport> {
    let general = Scope::General.to_string();

    // Collections and people: reused by normalized name, else created.
    let mut collections: Vec<Collection> = tx.query("1 ORDER BY sort, id", &[])?;
    let mut sort = collections.iter().map(|c| c.sort).fold(0.0, f64::max);
    let mut collection_ids = HashMap::new();
    for c in sorted_by(&doc.collections, |c| c.sort) {
        if let Some(found) = by_name(&collections, &c.name, |e| &e.name) {
            collection_ids.insert(c.id, found.id);
            continue;
        }
        sort += 1.0;
        let new = Collection {
            id: Id::new(),
            sort,
            ..c.clone()
        };
        tx.insert(&new)?;
        collection_ids.insert(c.id, new.id);
        collections.push(new);
    }
    let mut people: Vec<Person> = tx.query("1", &[])?;
    let mut person_ids = HashMap::new();
    for p in &doc.people {
        if let Some(found) = by_name(&people, &p.name, |e| &e.name) {
            person_ids.insert(p.id, found.id);
            continue;
        }
        let new = Person {
            id: Id::new(),
            ..p.clone()
        };
        tx.insert(&new)?;
        person_ids.insert(p.id, new.id);
        people.push(new);
    }

    // Keys and General numbers first: links in any text may point at any task.
    let mut taken: HashSet<String> = tx
        .query::<Project>("1", &[])?
        .into_iter()
        .map(|p| p.key.to_ascii_uppercase())
        .collect();
    let mut project_ids = HashMap::new();
    let mut new_keys = HashMap::new();
    let projects = sorted_by(&doc.projects, |p| p.sort);
    for p in &projects {
        let key = free_key(&p.key, &taken)?;
        taken.insert(key.clone());
        project_ids.insert(p.id, Id::new());
        new_keys.insert(p.id, key);
    }
    let mut counter: u32 = tx.setting(GENERAL_COUNTER)?.unwrap_or(1);
    let mut general_numbers = HashMap::new();
    let mut general_tasks: Vec<&Task> = doc
        .tasks
        .iter()
        .filter(|t| t.scope == Scope::General)
        .collect();
    general_tasks.sort_by_key(|t| t.number);
    for t in &general_tasks {
        general_numbers.insert(t.id, counter);
        counter = next_number(counter)?;
    }
    let links = LinkMap {
        keys: doc
            .projects
            .iter()
            .map(|p| (p.key.to_ascii_uppercase(), new_keys[&p.id].clone()))
            .collect(),
        general: general_tasks
            .iter()
            .map(|t| (t.number, general_numbers[&t.id]))
            .collect(),
    };
    let scope_of = |s: Scope| match s {
        Scope::General => Scope::General,
        Scope::Project(p) => Scope::Project(project_ids[&p]),
    };

    // Projects, after the existing ones, keeping their task numbers.
    let mut sort = tx
        .query::<Project>("1", &[])?
        .iter()
        .map(|p| p.sort)
        .fold(0.0, f64::max);
    for p in projects {
        let max_number = doc
            .tasks
            .iter()
            .filter(|t| t.scope == Scope::Project(p.id))
            .map(|t| t.number)
            .max()
            .unwrap_or(0);
        sort += 1.0;
        tx.insert(&Project {
            id: project_ids[&p.id],
            collection_id: collection_ids[&p.collection_id],
            key: new_keys[&p.id].clone(),
            sort,
            description_md: rewrite_links(&p.description_md, &links),
            next_number: p.next_number.max(next_number(max_number)?),
            ..p.clone()
        })?;
    }

    // Phases: projects' are copied (ids first, for `only_from`); General's are
    // matched by name to General's own, else its first phase.
    let general_phases: Vec<Phase> = tx.query("scope = ?1 ORDER BY sort, id", &[&general])?;
    let mut phase_ids: HashMap<Id, Id> = HashMap::new();
    for p in &doc.phases {
        let id = match p.scope {
            Scope::Project(_) => Id::new(),
            Scope::General => {
                by_name(&general_phases, &p.name, |e| &e.name)
                    .or(general_phases.first())
                    .ok_or_else(|| invalid("General has no phases"))?
                    .id
            }
        };
        phase_ids.insert(p.id, id);
    }
    for p in doc.phases.iter().filter(|p| p.scope != Scope::General) {
        let mut phase = p.clone();
        phase.id = phase_ids[&p.id];
        phase.scope = scope_of(p.scope);
        phase.rules.only_from = p.rules.only_from.iter().map(|f| phase_ids[f]).collect();
        tx.insert(&phase)?;
    }

    // Labels: projects' are copied; General's matched by name, else created.
    let mut general_labels: Vec<Label> = tx.query("scope = ?1", &[&general])?;
    let mut label_ids = HashMap::new();
    for l in &doc.labels {
        if l.scope == Scope::General {
            if let Some(found) = by_name(&general_labels, &l.name, |e| &e.name) {
                label_ids.insert(l.id, found.id);
                continue;
            }
        }
        let new = Label {
            id: Id::new(),
            scope: scope_of(l.scope),
            ..l.clone()
        };
        tx.insert(&new)?;
        label_ids.insert(l.id, new.id);
        if new.scope == Scope::General {
            general_labels.push(new);
        }
    }

    // Tasks. General ones go after the tasks already in their target column.
    let mut column_end: HashMap<Id, f64> = HashMap::new();
    let mut task_ids = HashMap::new();
    let mut tasks: Vec<&Task> = doc.tasks.iter().collect();
    tasks.sort_by(|a, b| a.sort.total_cmp(&b.sort));
    for t in tasks {
        let phase_id = phase_ids[&t.phase_id];
        let (number, sort) = match t.scope {
            Scope::Project(_) => (t.number, t.sort),
            Scope::General => {
                let end = match column_end.get(&phase_id) {
                    Some(end) => *end,
                    None => tx
                        .query::<Task>("phase_id = ?1", &[&phase_id])?
                        .iter()
                        .map(|t| t.sort)
                        .fold(0.0, f64::max),
                };
                column_end.insert(phase_id, end + 1.0);
                (general_numbers[&t.id], end + 1.0)
            }
        };
        let new = Task {
            id: Id::new(),
            scope: scope_of(t.scope),
            number,
            description_md: rewrite_links(&t.description_md, &links),
            phase_id,
            sort,
            label_ids: t.label_ids.iter().map(|l| label_ids[l]).collect(),
            assignee_id: t.assignee_id.map(|p| person_ids[&p]),
            ..t.clone()
        };
        tx.insert(&new)?;
        task_ids.insert(t.id, new.id);
    }
    if !general_tasks.is_empty() {
        // A counter, like `take_number`'s: it only moves forward and records no event.
        tx.set_setting(GENERAL_COUNTER, &counter)?;
    }

    for c in &doc.checklist_items {
        tx.insert(&ChecklistItem {
            id: Id::new(),
            task_id: task_ids[&c.task_id],
            ..c.clone()
        })?;
    }
    for d in &doc.dependencies {
        tx.insert(&Dependency {
            id: Id::new(),
            task_id: task_ids[&d.task_id],
            person_id: d.person_id.map(|p| person_ids[&p]),
            target_task_id: d.target_task_id.map(|t| task_ids[&t]),
            ..d.clone()
        })?;
    }

    // Notes. General ones go after General's own.
    let mut general_note_sort = tx
        .query::<Note>("scope = ?1", &[&general])?
        .iter()
        .map(|n| n.sort)
        .fold(0.0, f64::max);
    for n in sorted_by(&doc.notes, |n| n.sort) {
        let sort = match n.scope {
            Scope::Project(_) => n.sort,
            Scope::General => {
                general_note_sort += 1.0;
                general_note_sort
            }
        };
        tx.insert(&Note {
            id: Id::new(),
            scope: scope_of(n.scope),
            body_md: rewrite_links(&n.body_md, &links),
            sort,
            ..n.clone()
        })?;
    }

    // General's theme only fills an unset one.
    if let Some(theme) = &doc.general.theme {
        if general_theme_in(tx)?.is_none() {
            set_general_theme_in(tx, theme)?;
        }
    }

    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    Ok(ImportReport {
        projects: count(doc.projects.len()),
        tasks: count(doc.tasks.len()),
        notes: count(doc.notes.len()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        static BETWEEN_READS: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
            std::cell::RefCell::new(None);
    }

    /// Test seam: runs (once) the closure set by a test between two table reads.
    pub(super) fn between_reads() {
        if let Some(f) = BETWEEN_READS.with(|h| h.borrow_mut().take()) {
            f();
        }
    }

    /// Another process writing while an export reads must not tear the document:
    /// every table is read from the same snapshot.
    #[test]
    fn export_reads_one_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path(), crate::Origin::User).unwrap();
        let path = dir.path().to_path_buf();
        BETWEEN_READS.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                let mut other = Store::open(&path, crate::Origin::Mcp).unwrap();
                let c = other
                    .create_collection(crate::NewCollection {
                        name: "C".into(),
                        symbol: "folder".into(),
                        color: "#3B82F6".into(),
                    })
                    .unwrap();
                let p = other
                    .create_project(crate::NewProject {
                        collection_id: c.id,
                        name: "P".into(),
                        key: "PP".into(),
                        symbol: "rocket".into(),
                    })
                    .unwrap();
                other
                    .create_task(crate::NewTask {
                        scope: Scope::Project(p.id),
                        title: "t".into(),
                        ..Default::default()
                    })
                    .unwrap();
            }))
        });
        let mut doc = store.export_document(ExportScope::All).unwrap();
        assert!(doc.collections.is_empty());
        assert!(
            doc.projects.is_empty(),
            "project written after the snapshot"
        );
        assert!(doc.tasks.is_empty(), "task written after the snapshot");
        check(&mut doc).unwrap();
    }

    #[test]
    fn free_key_adds_letters_within_four_chars() {
        let taken = |keys: &[&str]| keys.iter().map(|k| k.to_string()).collect::<HashSet<_>>();
        assert_eq!(free_key("CX", &taken(&[])).unwrap(), "CX");
        assert_eq!(free_key("CX", &taken(&["CX"])).unwrap(), "CXA");
        assert_eq!(free_key("CX", &taken(&["CX", "CXA"])).unwrap(), "CXB");
        assert_eq!(free_key("ABC", &taken(&["ABC"])).unwrap(), "ABCA");
        assert!(free_key("ABCD", &taken(&["ABCD"])).is_err());
        let mut full: HashSet<String> = LETTERS.map(|l| format!("ABC{l}")).collect();
        full.insert("ABC".into());
        assert!(free_key("ABC", &full).is_err());
        // "GE" + "N" would be the reserved key.
        let mut ge: HashSet<String> = ('A'..='M').map(|l| format!("GE{l}")).collect();
        ge.insert("GE".into());
        assert_eq!(free_key("GE", &ge).unwrap(), "GEO");
    }

    #[test]
    fn rewrite_links_maps_known_ids_only() {
        let map = LinkMap {
            keys: HashMap::from([("CX".to_string(), "CXA".to_string())]),
            general: HashMap::from([(2, 7)]),
        };
        assert_eq!(
            rewrite_links(
                "a [[cx-1]] b [[GEN-2]] [[CX-3]] [[GEN-3]] [[BB-1]] [CX-1]",
                &map
            ),
            "a [[CXA-1]] b [[GEN-7]] [[CXA-3]] [[GEN-3]] [[BB-1]] [CX-1]"
        );
        assert_eq!(rewrite_links("ñ [[CX-01]]", &map), "ñ [[CXA-1]]");
        assert_eq!(rewrite_links("", &map), "");
    }

    #[test]
    fn attachment_names_are_plain() {
        assert_eq!(attachment_name("attachments/a.png"), Some("a.png"));
        for bad in [
            "attachments/",
            "attachments/../x",
            "attachments/a/b",
            "attachments/.hidden",
            "attachments\\x",
            "other/a.png",
            "/attachments/a.png",
            "attachmentsx/a.png",
        ] {
            assert_eq!(attachment_name(bad), None, "{bad}");
        }
    }
}
