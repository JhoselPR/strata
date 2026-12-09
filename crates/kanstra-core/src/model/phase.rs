//! Phases (board columns) and the `Scope` they belong to.

use std::fmt;

use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::{Id, Result, Row, Store};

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
    /// Placeholder until Task 6 defines `PhaseRules`.
    #[serde(default = "empty_rules")]
    pub rules: Value,
}

fn empty_rules() -> Value {
    Value::Object(Default::default())
}

impl Row for Phase {
    const TABLE: &'static str = "phases";
    const JSON_COLUMNS: &'static [&'static str] = &["rules"];
    fn id(&self) -> Id {
        self.id
    }
}

/// Name, color and `done` of the phases every scope starts with, in order.
const DEFAULT_PHASES: [(&str, &str, bool); 3] = [
    ("Por hacer", "#9CA3AF", false),
    ("En curso", "#3B82F6", false),
    ("Hecho", "#22C55E", true),
];

/// The default phases for `scope`, with fresh ids.
pub(crate) fn default_phases(scope: Scope) -> Vec<Phase> {
    DEFAULT_PHASES
        .iter()
        .enumerate()
        .map(|(i, (name, color, done))| Phase {
            id: Id::new(),
            scope,
            name: (*name).to_owned(),
            color: (*color).to_owned(),
            sort: (i + 1) as f64,
            done: *done,
            hidden: false,
            rules: empty_rules(),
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
        for p in default_phases(Scope::General) {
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
    /// Phases of a scope, ordered by `sort`.
    pub fn phases(&self, scope: Scope) -> Result<Vec<Phase>> {
        self.query("scope = ?1 ORDER BY sort, id", &[&scope.to_string()])
    }
}
