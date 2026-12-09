//! Phases (board columns) and the `Scope` they belong to.

use std::fmt;

use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::json;

use crate::model::label::ensure_scope;
use crate::model::task::Task;
use crate::model::{ensure_writable, non_empty, sort_at, validate_color};
use crate::text::normalize;
use crate::{Error, Id, PhaseRules, Result, Row, Store, Tx};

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
        return Err(Error::Validation(format!("phase already exists: {name}")));
    }
    Ok(())
}

impl Store {
    /// Creates a phase at the end of `scope`'s columns.
    pub fn create_phase(&mut self, scope: Scope, name: &str, color: &str) -> Result<Phase> {
        let name = non_empty("name", name)?;
        validate_color(color)?;
        self.write("Crear fase", |tx| {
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
        self.write("Editar fase", |tx| {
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
        self.write("Reordenar fase", |tx| {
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
        self.write("Eliminar fase", |tx| {
            let phase = tx.get::<Phase>(id)?;
            ensure_writable(tx, phase.scope)?;
            let target = tx.get::<Phase>(move_tasks_to)?;
            if target.id == phase.id {
                return Err(Error::Validation(
                    "cannot move tasks to the phase being deleted".into(),
                ));
            }
            if target.scope != phase.scope {
                return Err(Error::Validation(
                    "target phase belongs to another scope".into(),
                ));
            }
            let siblings = tx.query::<Phase>("scope = ?1", &[&phase.scope.to_string()])?;
            if siblings.len() <= 1 {
                return Err(Error::Validation(
                    "cannot delete the last phase of a scope".into(),
                ));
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
            return Err(Error::Validation(
                "wip_limit must be at least 1 (use None for no limit)".into(),
            ));
        }
        self.write("Reglas de fase", |tx| {
            let phase = tx.get::<Phase>(id)?;
            ensure_writable(tx, phase.scope)?;
            for from in &rules.only_from {
                if *from == id {
                    return Err(Error::Validation(
                        "only_from cannot include the phase itself".into(),
                    ));
                }
                if tx.get::<Phase>(*from)?.scope != phase.scope {
                    return Err(Error::Validation(format!(
                        "phase {from} belongs to another scope"
                    )));
                }
            }
            tx.update::<Phase>(id, "rules", json!(rules))?;
            tx.get(id)
        })
    }
}
