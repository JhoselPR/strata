//! Phases (board columns) and the `Scope` they belong to.

use std::fmt;

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::json;

use crate::model::label::ensure_scope;
use crate::model::task::Task;
use crate::model::{ensure_writable, non_empty, sort_at, validate_color};
use crate::text::normalize;
use crate::{Id, PhaseRules, Result, Row, Store, Tx};

/// Where tasks and phases live: the General space or one project.
/// Stored as TEXT: `"general"` or the project's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    General,
    Project(Id),
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Scope::General => f.write_str("general"),
            Scope::Project(id) => id.fmt(f),
        }
    }
}

impl Serialize for Scope {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Scope {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        if s == "general" {
            Ok(Scope::General)
        } else {
            s.parse()
                .map(Scope::Project)
                .map_err(serde::de::Error::custom)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Phase {
    pub id: Id,
    pub scope: Scope,
    pub name: String,
    pub color: String,
    pub sort: f64,
    pub done: bool,
    pub hidden: bool,
    #[serde(default)]
    pub rules: PhaseRules,
}

impl Row for Phase {
    const TABLE: &'static str = "phases";
    const JSON_COLUMNS: &'static [&'static str] = &["rules"];
}

/// Language the core names its own data in (the default phases). Stored in the
/// `app.locale` setting so the app and the MCP server agree; English by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    En,
    Es,
}

pub(crate) const LOCALE_KEY: &str = "app.locale";

/// The stored locale, read straight from SQL (also before any `Tx` exists).
pub(crate) fn locale_in(conn: &Connection) -> Result<Locale> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [LOCALE_KEY], |r| r.get(0))
        .optional()?;
    Ok(raw.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Locale::En))
}

/// Stores `locale`. System data: no event and no undo group.
pub(crate) fn store_locale(conn: &Connection, locale: Locale) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![LOCALE_KEY, serde_json::to_string(&locale)?],
    )?;
    Ok(())
}

/// Color and `done` of the phases every scope starts with, in order; names by locale.
const DEFAULT_PHASES: [(&str, &str, &str, bool); 3] = [
    ("To do", "Por hacer", "#9CA3AF", false),
    ("In progress", "En curso", "#3B82F6", false),
    ("Done", "Hecho", "#22C55E", true),
];

/// The default phases for `scope`, named in `locale`, with fresh ids.
pub(crate) fn default_phases(scope: Scope, locale: Locale) -> Vec<Phase> {
    DEFAULT_PHASES
        .iter()
        .enumerate()
        .map(|(i, (en, es, color, done))| Phase {
            id: Id::new(),
            scope,
            name: match locale {
                Locale::En => *en,
                Locale::Es => *es,
            }
            .to_owned(),
            color: (*color).to_owned(),
            sort: (i + 1) as f64,
            done: *done,
            hidden: false,
            rules: PhaseRules::default(),
        })
        .collect()
}

/// Seeds General's phases and task counter if missing. System data: it goes
/// straight to SQL, so it records no events and no undo group.
pub(crate) fn seed_general(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let seeded: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM phases WHERE scope = 'general')",
        [],
        |r| r.get(0),
    )?;
    if !seeded {
        let locale = locale_in(&tx)?;
        for p in default_phases(Scope::General, locale) {
            tx.execute(
                "INSERT INTO phases (id, scope, name, color, sort, done, hidden, rules)
                 VALUES (?1, 'general', ?2, ?3, ?4, ?5, 0, '{}')",
                params![p.id, p.name, p.color, p.sort, p.done],
            )?;
        }
    }
    tx.execute(
        "INSERT OR IGNORE INTO settings (key, value) VALUES ('general_next_number', '1')",
        [],
    )?;
    tx.commit()?;
    Ok(())
}

impl Store {
    /// The language the core names new default phases in.
    pub fn locale(&self) -> Result<Locale> {
        locale_in(&self.conn)
    }

    /// Phases of a scope, ordered by `sort`.
    pub fn phases(&self, scope: Scope) -> Result<Vec<Phase>> {
        self.query("scope = ?1 ORDER BY sort, id", &[&scope.to_string()])
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhasePatch {
    pub name: Option<String>,
    pub color: Option<String>,
    pub done: Option<bool>,
    pub hidden: Option<bool>,
}

const ORDER: &str = "ORDER BY sort, id";

fn ensure_unique(tx: &Tx<'_>, scope: Scope, name: &str, except: Option<Id>) -> Result<()> {
    let wanted = normalize(name);
    let taken = tx
        .query::<Phase>("scope = ?1", &[&scope.to_string()])?
        .iter()
        .any(|p| Some(p.id) != except && normalize(&p.name) == wanted);
    if taken {
        return Err(crate::invalid::invalid("phase.exists", [name]));
    }
    Ok(())
}

impl Store {
    /// Creates a phase at the end of `scope`'s columns.
    pub fn create_phase(&mut self, scope: Scope, name: &str, color: &str) -> Result<Phase> {
        let name = non_empty("name", name)?;
        validate_color(color)?;
        self.write("phase.create", |tx| {
            ensure_scope(tx, scope)?;
            ensure_writable(tx, scope)?;
            ensure_unique(tx, scope, &name, None)?;
            let sorts: Vec<f64> = tx
                .query::<Phase>(&format!("scope = ?1 {ORDER}"), &[&scope.to_string()])?
                .iter()
                .map(|p| p.sort)
                .collect();
            let phase = Phase {
                id: Id::new(),
                scope,
                name,
                color: color.to_owned(),
                sort: sort_at(&sorts, sorts.len()),
                done: false,
                hidden: false,
                rules: PhaseRules::default(),
            };
            tx.insert(&phase)?;
            Ok(phase)
        })
    }

    pub fn update_phase(&mut self, id: Id, patch: PhasePatch) -> Result<Phase> {
        let name = patch
            .name
            .as_deref()
            .map(|n| non_empty("name", n))
            .transpose()?;
        if let Some(color) = &patch.color {
            validate_color(color)?;
        }
        self.write("phase.edit", |tx| {
            let phase = tx.get::<Phase>(id)?;
            ensure_writable(tx, phase.scope)?;
            if let Some(name) = &name {
                ensure_unique(tx, phase.scope, name, Some(id))?;
            }
            let fields = [
                ("name", name.map(|v| json!(v))),
                ("color", patch.color.map(|v| json!(v))),
                ("done", patch.done.map(|v| json!(v))),
                ("hidden", patch.hidden.map(|v| json!(v))),
            ];
            for (field, value) in fields {
                if let Some(value) = value {
                    tx.update::<Phase>(id, field, value)?;
                }
            }
            tx.get(id)
        })
    }

    /// Moves a phase to position `index` among its scope's phases (past the end = last).
    pub fn reorder_phase(&mut self, id: Id, index: usize) -> Result<()> {
        self.write("phase.reorder", |tx| {
            let phase = tx.get::<Phase>(id)?;
            ensure_writable(tx, phase.scope)?;
            let sorts: Vec<f64> = tx
                .query::<Phase>(
                    &format!("scope = ?1 AND id != ?2 {ORDER}"),
                    &[&phase.scope.to_string(), &id],
                )?
                .iter()
                .map(|p| p.sort)
                .collect();
            tx.update::<Phase>(id, "sort", json!(sort_at(&sorts, index)))
        })
    }

    /// Deletes a phase; all its tasks (archived included) go to the end of
    /// `move_tasks_to`, keeping their relative order.
    pub fn delete_phase(&mut self, id: Id, move_tasks_to: Id) -> Result<()> {
        self.write("phase.delete", |tx| {
            let phase = tx.get::<Phase>(id)?;
            ensure_writable(tx, phase.scope)?;
            let target = tx.get::<Phase>(move_tasks_to)?;
            if target.id == phase.id {
                return Err(crate::invalid::invalid0("phase.delete_into_itself"));
            }
            if target.scope != phase.scope {
                return Err(crate::invalid::invalid0("phase.target_scope"));
            }
            let siblings = tx.query::<Phase>("scope = ?1", &[&phase.scope.to_string()])?;
            if siblings.len() <= 1 {
                return Err(crate::invalid::invalid0("phase.delete_last"));
            }
            let mut last = tx
                .query::<Task>(
                    "phase_id = ?1 ORDER BY sort DESC, id DESC LIMIT 1",
                    &[&target.id],
                )?
                .first()
                .map_or(0.0, |t| t.sort);
            for task in tx.query::<Task>("phase_id = ?1 ORDER BY sort, id", &[&id])? {
                last += 1.0;
                tx.update::<Task>(task.id, "phase_id", json!(target.id))?;
                tx.update::<Task>(task.id, "sort", json!(last))?;
            }
            for other in siblings.iter().filter(|p| p.id != id) {
                if other.rules.only_from.contains(&id) {
                    let mut rules = other.rules.clone();
                    rules.only_from.retain(|p| *p != id);
                    tx.update::<Phase>(other.id, "rules", json!(rules))?;
                }
            }
            tx.delete::<Phase>(id)
        })
    }

    /// Replaces a phase's rules. `only_from` must name other phases of the same scope.
    pub fn set_phase_rules(&mut self, id: Id, rules: PhaseRules) -> Result<Phase> {
        if rules.wip_limit == Some(0) {
            return Err(crate::invalid::invalid0("phase.wip_min"));
        }
        self.write("phase.rules", |tx| {
            let phase = tx.get::<Phase>(id)?;
            ensure_writable(tx, phase.scope)?;
            for from in &rules.only_from {
                if *from == id {
                    return Err(crate::invalid::invalid0("phase.only_from_self"));
                }
                if tx.get::<Phase>(*from)?.scope != phase.scope {
                    return Err(crate::invalid::invalid("phase.only_from_scope", [from]));
                }
            }
            tx.update::<Phase>(id, "rules", json!(rules))?;
            tx.get(id)
        })
    }
}
