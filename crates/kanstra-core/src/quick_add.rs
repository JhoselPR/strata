//! Command-bar quick syntax: `Revisar webhook #bug !alta @ana ^vie >Revisión`.

use chrono::{Datelike, Duration, NaiveDate};

use crate::model::label::ensure_scope;
use crate::model::task::{create_task_in, date_in_range};
use crate::model::{ensure_writable, non_empty};
use crate::text::normalize;
use crate::{Id, Label, NewTask, Person, Phase, Priority, Result, Scope, Store, Task, Tx};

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
pub struct ResolvedQuickAdd {
    pub task: NewTask,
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

/// Resolves names to ids inside the caller's write, creating the labels that do
/// not exist yet. Unknown person or phase go to `unresolved`.
fn resolve_in(tx: &mut Tx<'_>, scope: Scope, q: &QuickAdd) -> Result<ResolvedQuickAdd> {
    ensure_scope(tx, scope)?;
    ensure_writable(tx, scope)?;
    let mut known = tx.query::<Label>("scope = ?1", &[&scope.to_string()])?;
    let mut label_ids: Vec<Id> = Vec::new();
    for name in &q.labels {
        let wanted = normalize(name);
        let id = match known.iter().find(|l| normalize(&l.name) == wanted) {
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
                known.push(label);
                id
            }
        };
        if !label_ids.contains(&id) {
            label_ids.push(id);
        }
    }
    let mut unresolved = Vec::new();
    let assignee_id = match &q.assignee {
        Some(name) => {
            let wanted = normalize(name);
            let found = tx
                .query::<Person>("1", &[])?
                .into_iter()
                .find(|p| normalize(&p.name) == wanted);
            if found.is_none() {
                unresolved.push(name.clone());
            }
            found.map(|p| p.id)
        }
        None => None,
    };
    let phase_id = match &q.phase {
        Some(text) => {
            let wanted = normalize(text);
            let mut phases =
                tx.query::<Phase>("scope = ?1 ORDER BY sort, id", &[&scope.to_string()])?;
            phases.retain(|p| normalize(&p.name).starts_with(&wanted));
            if phases.is_empty() {
                unresolved.push(text.clone());
            }
            phases.first().map(|p| p.id)
        }
        None => None,
    };
    Ok(ResolvedQuickAdd {
        task: NewTask {
            scope,
            title: q.title.clone(),
            phase_id,
            priority: q.priority.unwrap_or_default(),
            label_ids,
            assignee_id,
            start_date: None,
            due_date: q.due,
        },
        unresolved,
    })
}

impl Store {
    /// Resolves names to ids inside one write (one undo step), creating the
    /// labels that do not exist yet. Unknown person or phase go to `unresolved`.
    /// Creating the task does not need this: `quick_add` does both at once.
    pub fn resolve_quick_add(&mut self, scope: Scope, q: &QuickAdd) -> Result<ResolvedQuickAdd> {
        self.write("Añadir tarea rápida", |tx| resolve_in(tx, scope, q))
    }

    /// Creates the task typed in the command bar, in ONE write (one undo step):
    /// resolves names, creates the missing labels and the task. Returns the task
    /// and the values that matched nothing (unknown person or phase; an unknown
    /// phase means the scope's first phase). A blank title is `Validation` and
    /// writes nothing.
    pub fn quick_add(&mut self, scope: Scope, q: &QuickAdd) -> Result<(Task, Vec<String>)> {
        let title = non_empty("title", &q.title)?;
        self.write("Añadir tarea rápida", |tx| {
            let resolved = resolve_in(tx, scope, q)?;
            let task = create_task_in(tx, resolved.task, title)?;
            Ok((task, resolved.unresolved))
        })
    }
}
