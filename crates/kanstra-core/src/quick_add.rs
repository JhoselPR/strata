//! Command-bar quick syntax: `Revisar webhook #bug !alta @ana ^vie >Revisión`.

use chrono::{Datelike, Duration, NaiveDate};

use crate::model::label::ensure_scope;
use crate::model::task::{create_task_in, date_in_range, validate_dates};
use crate::model::{ensure_writable, non_empty};
use crate::text::normalize;
use crate::{Error, Id, Label, NewTask, Person, Phase, Priority, Result, Scope, Store, Task};

/// Stripped from the end of `#label`, `@person` and unquoted `>phase` values.
const TRAILING_PUNCTUATION: &[char] = &[',', '.', ';', ':', '!', '?'];

/// Color given to labels created on the fly.
const NEW_LABEL_COLOR: &str = "#6B7280";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QuickAdd {
    pub title: String,
    pub labels: Vec<String>,
    pub priority: Option<Priority>,
    pub assignee: Option<String>,
    pub due: Option<NaiveDate>,
    pub phase: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuickAddPreview {
    /// `label_ids` holds only the labels that already exist.
    pub task: NewTask,
    /// Label names that `quick_add` would create.
    pub labels_to_create: Vec<String>,
    /// Typed values that matched nothing (unknown person or phase).
    pub unresolved: Vec<String>,
}

fn parse_priority(v: &str) -> Option<Priority> {
    Some(match normalize(v).as_str() {
        "urgente" => Priority::Urgent,
        "alta" => Priority::High,
        "media" => Priority::Medium,
        "baja" => Priority::Low,
        _ => return None,
    })
}

/// A due date typed after `^`, within the accepted range (else `None`: the word
/// stays in the title).
fn parse_due(v: &str, today: NaiveDate) -> Option<NaiveDate> {
    parse_due_any(v, today).filter(|d| date_in_range(*d))
}

fn parse_due_any(v: &str, today: NaiveDate) -> Option<NaiveDate> {
    let n = normalize(v);
    match n.as_str() {
        "hoy" => return Some(today),
        "manana" => return today.checked_add_signed(Duration::days(1)),
        _ => {}
    }
    let weekday = ["lun", "mar", "mie", "jue", "vie", "sab", "dom"]
        .iter()
        .position(|d| *d == n);
    if let Some(target) = weekday {
        let now = today.weekday().num_days_from_monday() as i64;
        let ahead = (target as i64 - now).rem_euclid(7);
        return today.checked_add_signed(Duration::days(ahead));
    }
    if let Some((d, m)) = v.split_once('/') {
        let digits =
            |s: &str| !s.is_empty() && s.len() <= 2 && s.bytes().all(|b| b.is_ascii_digit());
        if !digits(d) || !digits(m) {
            return None;
        }
        let (d, m): (u32, u32) = (d.parse().ok()?, m.parse().ok()?);
        let this = NaiveDate::from_ymd_opt(today.year(), m, d)?;
        return if this >= today {
            Some(this)
        } else {
            NaiveDate::from_ymd_opt(today.year().checked_add(1)?, m, d)
        };
    }
    let b = v.as_bytes();
    let iso = b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        });
    if iso {
        return NaiveDate::parse_from_str(v, "%Y-%m-%d").ok();
    }
    None
}

/// Pure parser. Unrecognised or invalid tokens stay in the title verbatim.
pub fn parse_quick_add(input: &str, today: NaiveDate) -> QuickAdd {
    let words: Vec<&str> = input.split_whitespace().collect();
    let mut q = QuickAdd::default();
    let mut title: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let word = words[i];
        i += 1;
        let mut chars = word.chars();
        let (sigil, rest) = match chars.next() {
            Some(c @ ('#' | '!' | '@' | '^' | '>')) => (c, chars.as_str()),
            _ => {
                title.push(word);
                continue;
            }
        };
        let mut consumed = false;
        // Sentence punctuation after a name is not part of it: "#bug." → "bug".
        let name = rest.trim_end_matches(TRAILING_PUNCTUATION);
        match sigil {
            '#' if !name.is_empty() => {
                if !q.labels.iter().any(|l| normalize(l) == normalize(name)) {
                    q.labels.push(name.to_owned());
                }
                consumed = true;
            }
            '@' if !name.is_empty() => {
                q.assignee = Some(name.to_owned());
                consumed = true;
            }
            '!' => {
                if let Some(p) = parse_priority(rest) {
                    q.priority = Some(p);
                    consumed = true;
                }
            }
            '^' => {
                if let Some(d) = parse_due(rest, today) {
                    q.due = Some(d);
                    consumed = true;
                }
            }
            '>' if rest.starts_with('"') => {
                // Quoted value: runs until a word ending in the closing quote.
                let mut parts = vec![&rest[1..]];
                let mut j = i;
                let mut closed = rest.len() > 1 && rest.ends_with('"');
                if closed {
                    parts = vec![&rest[1..rest.len() - 1]];
                }
                while !closed && j < words.len() {
                    let w = words[j];
                    j += 1;
                    if let Some(stripped) = w.strip_suffix('"') {
                        parts.push(stripped);
                        closed = true;
                    } else {
                        parts.push(w);
                    }
                }
                let value = parts
                    .join(" ")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if closed && !value.is_empty() {
                    q.phase = Some(value);
                    i = j;
                    consumed = true;
                }
            }
            '>' if !name.is_empty() => {
                q.phase = Some(name.to_owned());
                consumed = true;
            }
            _ => {}
        }
        if !consumed {
            title.push(word);
        }
    }
    q.title = title.join(" ");
    q
}

/// Names matched against what already exists. Pure: no reads, no writes.
struct Matched {
    /// Ids of the labels that already exist, deduped.
    label_ids: Vec<Id>,
    /// Label names to create (first spelling, deduped by `normalize`).
    labels_to_create: Vec<String>,
    assignee_id: Option<Id>,
    phase_id: Option<Id>,
    unresolved: Vec<String>,
}

/// Shared by the preview and the write path. `phases` must be in column order.
fn match_names(labels: &[Label], people: &[Person], phases: &[Phase], q: &QuickAdd) -> Matched {
    let mut label_ids: Vec<Id> = Vec::new();
    let mut labels_to_create: Vec<String> = Vec::new();
    for name in &q.labels {
        let wanted = normalize(name);
        match labels.iter().find(|l| normalize(&l.name) == wanted) {
            Some(l) => {
                if !label_ids.contains(&l.id) {
                    label_ids.push(l.id);
                }
            }
            None => {
                if !labels_to_create.iter().any(|n| normalize(n) == wanted) {
                    labels_to_create.push(name.clone());
                }
            }
        }
    }
    let mut unresolved = Vec::new();
    let assignee_id = q.assignee.as_ref().and_then(|name| {
        let wanted = normalize(name);
        let found = people.iter().find(|p| normalize(&p.name) == wanted);
        if found.is_none() {
            unresolved.push(name.clone());
        }
        found.map(|p| p.id)
    });
    let phase_id = q.phase.as_ref().and_then(|text| {
        let wanted = normalize(text);
        let found = phases
            .iter()
            .find(|p| normalize(&p.name).starts_with(&wanted));
        if found.is_none() {
            unresolved.push(text.clone());
        }
        found.map(|p| p.id)
    });
    Matched {
        label_ids,
        labels_to_create,
        assignee_id,
        phase_id,
        unresolved,
    }
}

fn new_task(scope: Scope, q: &QuickAdd, m: &Matched, label_ids: Vec<Id>) -> NewTask {
    NewTask {
        scope,
        title: q.title.clone(),
        phase_id: m.phase_id,
        priority: q.priority.unwrap_or_default(),
        label_ids,
        assignee_id: m.assignee_id,
        start_date: None,
        due_date: q.due,
    }
}

impl Store {
    /// Read-only: resolves the typed names against what exists, without writing
    /// anything. Missing labels go to `labels_to_create`, unknown person or phase
    /// to `unresolved`. A missing scope is `NotFound`; an archived one `Archived`.
    pub fn preview_quick_add(&self, scope: Scope, q: &QuickAdd) -> Result<QuickAddPreview> {
        if let Scope::Project(id) = scope {
            if self.project(id)?.archived_at.is_some() {
                return Err(Error::Archived);
            }
        }
        let scope_sql = scope.to_string();
        let labels = self.query::<Label>("scope = ?1", &[&scope_sql])?;
        let people = self.query::<Person>("1", &[])?;
        let phases = self.query::<Phase>("scope = ?1 ORDER BY sort, id", &[&scope_sql])?;
        let m = match_names(&labels, &people, &phases, q);
        Ok(QuickAddPreview {
            task: new_task(scope, q, &m, m.label_ids.clone()),
            labels_to_create: m.labels_to_create,
            unresolved: m.unresolved,
        })
    }

    /// Creates the task typed in the command bar, in ONE write (one undo step):
    /// resolves names, creates the missing labels and the task. Returns the task
    /// and the values that matched nothing (unknown person or phase; an unknown
    /// phase means the scope's first phase). A blank title or an out-of-range
    /// date is `Validation` and writes nothing.
    pub fn quick_add(&mut self, scope: Scope, q: &QuickAdd) -> Result<(Task, Vec<String>)> {
        let title = non_empty("title", &q.title)?;
        validate_dates(None, q.due)?;
        self.write("Añadir tarea rápida", |tx| {
            ensure_scope(tx, scope)?;
            ensure_writable(tx, scope)?;
            let scope_sql = scope.to_string();
            let mut labels = tx.query::<Label>("scope = ?1", &[&scope_sql])?;
            let people = tx.query::<Person>("1", &[])?;
            let phases = tx.query::<Phase>("scope = ?1 ORDER BY sort, id", &[&scope_sql])?;
            let m = match_names(&labels, &people, &phases, q);
            // Created labels slot in after the existing ones, in typed order.
            let mut label_ids = Vec::new();
            for name in &q.labels {
                let wanted = normalize(name);
                let id = match labels.iter().find(|l| normalize(&l.name) == wanted) {
                    Some(l) => l.id,
                    None => {
                        let label = Label {
                            id: Id::new(),
                            scope,
                            name: name.clone(),
                            color: NEW_LABEL_COLOR.to_owned(),
                        };
                        tx.insert(&label)?;
                        let id = label.id;
                        labels.push(label);
                        id
                    }
                };
                if !label_ids.contains(&id) {
                    label_ids.push(id);
                }
            }
            let task = create_task_in(tx, new_task(scope, q, &m, label_ids), title)?;
            Ok((task, m.unresolved))
        })
    }
}
