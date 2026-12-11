//! Read-only queries: filtered task lists, project summary and the weekly calendar.
//!
//! Dates are stored as `YYYY-MM-DD` text, so range tests compare strings in SQL.
//! Weeks run Monday to Sunday. `Phase.hidden` is a UI concern and is ignored here.

use std::collections::HashMap;

use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::ToSql;

use crate::model::label::Label;
use crate::text::normalize;
use crate::write::query_rows;
use crate::{Id, Result, Scope, Store, Task};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TaskQuery {
    /// `None`: General plus every non-archived project.
    pub scope: Option<Scope>,
    pub phase_id: Option<Id>,
    /// A task matches when it has all these labels (compared with `normalize`, per scope).
    pub label_names: Vec<String>,
    pub assignee_id: Option<Id>,
    /// Any day of the wanted Monday–Sunday week.
    pub this_week_of: Option<NaiveDate>,
    pub pinned_only: bool,
    /// Include archived tasks and tasks of archived projects.
    pub include_archived: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectSummary {
    pub open: u32,
    pub due_this_week: u32,
    pub next_task: Option<Id>,
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalendarItem {
    pub task_id: Id,
    pub title: String,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub done: bool,
    pub scope: Scope,
}

/// Card counters of one task: checklist progress and unresolved dependencies.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskStats {
    pub task_id: Id,
    pub checklist_done: u32,
    pub checklist_total: u32,
    pub pending_dependencies: u32,
}

const DAY: &str = "%Y-%m-%d";
pub(crate) const ACTIVE_SCOPE: &str =
    "(scope = 'general' OR scope IN (SELECT id FROM projects WHERE archived_at IS NULL))";

/// Monday and Sunday of the week containing `day`.
/// `Validation` when the week runs past the dates chrono can represent.
fn week_bounds(day: NaiveDate) -> Result<(NaiveDate, NaiveDate)> {
    let back = Duration::days(i64::from(day.weekday().num_days_from_monday()));
    let monday = day.checked_sub_signed(back);
    let sunday = monday.and_then(|m| m.checked_add_signed(Duration::days(6)));
    match (monday, sunday) {
        (Some(monday), Some(sunday)) => Ok((monday, sunday)),
        _ => Err(crate::invalid::invalid("week.out_of_range", [day])),
    }
}

fn parse_scope(s: &str) -> Result<Scope> {
    if s == "general" {
        Ok(Scope::General)
    } else {
        s.parse()
            .map(Scope::Project)
            .map_err(|_| crate::invalid::invalid("scope.invalid", [s]))
    }
}

fn parse_day(s: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(s, DAY).map_err(|_| crate::invalid::invalid("date.invalid", [s]))
}

/// Builds `WHERE` fragments with numbered placeholders.
#[derive(Default)]
struct Where {
    parts: Vec<String>,
    params: Vec<String>,
}

impl Where {
    fn raw(&mut self, sql: &str) {
        self.parts.push(sql.to_owned());
    }
    /// Adds `sql` with `{}` replaced by the next placeholder.
    fn bind(&mut self, sql: &str, value: String) {
        self.params.push(value);
        self.parts
            .push(sql.replace("{}", &format!("?{}", self.params.len())));
    }
    fn params(&self) -> Vec<&dyn ToSql> {
        self.params.iter().map(|p| p as &dyn ToSql).collect()
    }
    fn sql(&self) -> String {
        if self.parts.is_empty() {
            "1".into()
        } else {
            self.parts.join(" AND ")
        }
    }
}

/// Ranks for ordering: scopes (General, then projects as `list_projects`) and phases.
struct Order {
    scopes: HashMap<String, usize>,
    phases: HashMap<Id, (f64, bool)>,
}

impl Order {
    fn load(store: &Store) -> Result<Order> {
        let mut scopes = HashMap::from([("general".to_owned(), 0)]);
        for (i, p) in store.list_projects(true)?.iter().enumerate() {
            scopes.insert(p.id.to_string(), i + 1);
        }
        let mut stmt = store
            .conn
            .prepare_cached("SELECT id, sort, done FROM phases")?;
        let phases = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, Id>(0)?,
                    (r.get::<_, f64>(1)?, r.get::<_, bool>(2)?),
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(Order { scopes, phases })
    }

    fn scope(&self, s: &Scope) -> usize {
        self.scopes
            .get(&s.to_string())
            .copied()
            .unwrap_or(usize::MAX)
    }
    fn phase_sort(&self, id: Id) -> f64 {
        self.phases.get(&id).map_or(f64::MAX, |p| p.0)
    }
    fn is_done(&self, id: Id) -> bool {
        self.phases.get(&id).is_some_and(|p| p.1)
    }

    fn sort_tasks(&self, tasks: &mut [Task]) {
        tasks.sort_by(|a, b| {
            self.scope(&a.scope)
                .cmp(&self.scope(&b.scope))
                .then(
                    self.phase_sort(a.phase_id)
                        .total_cmp(&self.phase_sort(b.phase_id)),
                )
                .then(a.phase_id.cmp(&b.phase_id))
                .then(a.sort.total_cmp(&b.sort))
                .then(a.id.cmp(&b.id))
        });
    }
}

fn scope_filter(w: &mut Where, scope: Option<Scope>) {
    if let Some(s) = scope {
        w.bind("scope = {}", s.to_string());
    }
    w.raw(ACTIVE_SCOPE);
}

impl Store {
    pub fn list_tasks(&self, q: &TaskQuery) -> Result<Vec<Task>> {
        let mut w = Where::default();
        if let Some(s) = q.scope {
            w.bind("scope = {}", s.to_string());
        }
        if !q.include_archived {
            w.raw("archived_at IS NULL");
            w.raw(ACTIVE_SCOPE);
        }
        if let Some(id) = q.phase_id {
            w.bind("phase_id = {}", id.to_string());
        }
        if let Some(id) = q.assignee_id {
            w.bind("assignee_id = {}", id.to_string());
        }
        if q.pinned_only {
            w.raw("pinned = 1");
        }
        if let Some(day) = q.this_week_of {
            let (mon, sun) = week_bounds(day)?;
            w.params.push(mon.format(DAY).to_string());
            w.params.push(sun.format(DAY).to_string());
            let (m, s) = (w.params.len() - 1, w.params.len());
            w.raw(&format!(
                "((COALESCE(start_date, due_date) <= ?{s} AND COALESCE(due_date, start_date) >= ?{m})
                  OR (due_date < ?{m} AND phase_id IN (SELECT id FROM phases WHERE done = 0)))"
            ));
        }
        let mut tasks: Vec<Task> = query_rows(&self.conn, &w.sql(), &w.params())?;

        if !q.label_names.is_empty() {
            let wanted: Vec<String> = q.label_names.iter().map(|n| normalize(n)).collect();
            let mut ids: HashMap<(String, String), Id> = HashMap::new();
            for l in query_rows::<Label>(&self.conn, "1", &[])? {
                ids.insert((l.scope.to_string(), normalize(&l.name)), l.id);
            }
            tasks.retain(|t| {
                let scope = t.scope.to_string();
                wanted.iter().all(|name| {
                    ids.get(&(scope.clone(), name.clone()))
                        .is_some_and(|id| t.label_ids.contains(id))
                })
            });
        }
        Order::load(self)?.sort_tasks(&mut tasks);
        Ok(tasks)
    }

    pub fn project_summary(&self, scope: Scope, today: NaiveDate) -> Result<ProjectSummary> {
        let mut w = Where::default();
        scope_filter(&mut w, Some(scope));
        w.raw("archived_at IS NULL");
        let tasks: Vec<Task> = query_rows(&self.conn, &w.sql(), &w.params())?;
        let order = Order::load(self)?;
        let (mon, sun) = week_bounds(today)?;
        let mut s = ProjectSummary {
            open: 0,
            due_this_week: 0,
            next_task: None,
            done: 0,
            total: 0,
        };
        let mut open = Vec::new();
        for t in &tasks {
            s.total += 1;
            if order.is_done(t.phase_id) {
                s.done += 1;
                continue;
            }
            s.open += 1;
            if t.due_date.is_some_and(|d| d >= mon && d <= sun) {
                s.due_this_week += 1;
            }
            open.push(t);
        }
        // Earliest due date; otherwise highest priority; then lowest sort.
        let best = |a: &&Task, b: &&Task| {
            b.priority
                .cmp(&a.priority)
                .then(a.sort.total_cmp(&b.sort))
                .then(
                    order
                        .phase_sort(a.phase_id)
                        .total_cmp(&order.phase_sort(b.phase_id)),
                )
                .then(a.id.cmp(&b.id))
        };
        s.next_task = open
            .iter()
            .filter(|t| t.due_date.is_some())
            .min_by(|a, b| a.due_date.cmp(&b.due_date).then_with(|| best(a, b)))
            .or_else(|| open.iter().min_by(|a, b| best(a, b)))
            .map(|t| t.id);
        Ok(s)
    }

    /// Items of the Monday–Sunday week containing `any_day`, in date order.
    pub fn calendar_week(
        &self,
        scope: Option<Scope>,
        any_day: NaiveDate,
    ) -> Result<Vec<CalendarItem>> {
        let (mon, sun) = week_bounds(any_day)?;
        let mut w = Where::default();
        scope_filter(&mut w, scope);
        w.raw("archived_at IS NULL");
        w.params.push(mon.format(DAY).to_string());
        w.params.push(sun.format(DAY).to_string());
        let (m, s) = (w.params.len() - 1, w.params.len());
        w.raw(&format!(
            "COALESCE(start_date, due_date) <= ?{s} AND COALESCE(due_date, start_date) >= ?{m}"
        ));
        let sql = format!(
            "SELECT id, title, start_date, due_date, scope, phase_id, sort FROM tasks WHERE {}",
            w.sql()
        );
        let order = Order::load(self)?;
        let mut stmt = self.conn.prepare_cached(&sql)?;
        let mut rows = stmt.query(w.params().as_slice())?;
        let mut items = Vec::new();
        while let Some(r) = rows.next()? {
            let start: Option<String> = r.get(2)?;
            let due: Option<String> = r.get(3)?;
            let (from, to) = match (start, due) {
                (Some(s), Some(d)) => (parse_day(&s)?, parse_day(&d)?),
                (Some(x), None) | (None, Some(x)) => (parse_day(&x)?, parse_day(&x)?),
                (None, None) => continue,
            };
            let phase: Id = r.get(5)?;
            let scope = parse_scope(&r.get::<_, String>(4)?)?;
            items.push((
                (
                    from,
                    to,
                    order.scope(&scope),
                    order.phase_sort(phase),
                    r.get::<_, f64>(6)?,
                ),
                CalendarItem {
                    task_id: r.get(0)?,
                    title: r.get(1)?,
                    from,
                    to,
                    done: order.is_done(phase),
                    scope,
                },
            ));
        }
        items.sort_by(|(a, ai), (b, bi)| {
            (a.0, a.1, a.2)
                .cmp(&(b.0, b.1, b.2))
                .then(a.3.total_cmp(&b.3))
                .then(a.4.total_cmp(&b.4))
                .then(ai.task_id.cmp(&bi.task_id))
        });
        Ok(items.into_iter().map(|(_, i)| i).collect())
    }

    /// Open (not in a done phase), non-archived tasks without any date.
    pub fn unscheduled(&self, scope: Option<Scope>) -> Result<Vec<Task>> {
        let mut w = Where::default();
        scope_filter(&mut w, scope);
        w.raw("archived_at IS NULL AND start_date IS NULL AND due_date IS NULL");
        w.raw("phase_id IN (SELECT id FROM phases WHERE done = 0)");
        let mut tasks: Vec<Task> = query_rows(&self.conn, &w.sql(), &w.params())?;
        Order::load(self)?.sort_tasks(&mut tasks);
        Ok(tasks)
    }
}

impl Store {
    /// Card counters for `ids`, in the same order. Two grouped queries, not one per task.
    /// Pending dependencies follow `count_pending`: a task dependency is pending while its
    /// target is outside a `done` phase; the others while `resolved_manual = 0`.
    pub fn task_stats(&self, ids: &[Id]) -> Result<Vec<TaskStats>> {
        let mut checklist: HashMap<Id, (u32, u32)> = HashMap::new();
        let mut stmt = self.conn.prepare(
            "SELECT task_id, COALESCE(SUM(done), 0), COUNT(*) FROM checklist_items GROUP BY task_id",
        )?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get(1)?, r.get(2)?)))? {
            let (id, done, total) = row?;
            checklist.insert(id, (done, total));
        }
        let mut pending: HashMap<Id, u32> = HashMap::new();
        let mut stmt = self.conn.prepare(
            "SELECT d.task_id, COUNT(*) FROM dependencies d
             LEFT JOIN tasks t ON t.id = d.target_task_id
             LEFT JOIN phases p ON p.id = t.phase_id
             WHERE CASE WHEN d.kind = 'task' AND d.target_task_id IS NOT NULL
                        THEN COALESCE(p.done, 0) = 0
                        ELSE d.resolved_manual = 0 END
             GROUP BY d.task_id",
        )?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get(1)?)))? {
            let (id, n) = row?;
            pending.insert(id, n);
        }
        Ok(ids
            .iter()
            .map(|id| {
                let (checklist_done, checklist_total) =
                    checklist.get(id).copied().unwrap_or((0, 0));
                TaskStats {
                    task_id: *id,
                    checklist_done,
                    checklist_total,
                    pending_dependencies: pending.get(id).copied().unwrap_or(0),
                }
            })
            .collect())
    }
}
