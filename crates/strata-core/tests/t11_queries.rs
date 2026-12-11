use chrono::NaiveDate;
use strata_core::{
    Id, NewCollection, NewProject, NewTask, Origin, PhasePatch, Priority, Scope, Store, TaskPatch,
    TaskQuery,
};

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn open(dir: &tempfile::TempDir) -> Store {
    Store::open(dir.path(), Origin::User).unwrap()
}

fn project(store: &mut Store, key: &str) -> Scope {
    let c = store
        .create_collection(NewCollection {
            name: format!("Col {key}"),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap();
    let p = store
        .create_project(NewProject {
            collection_id: c.id,
            name: format!("Proyecto {key}"),
            key: key.into(),
            symbol: "rocket".into(),
        })
        .unwrap();
    Scope::Project(p.id)
}

fn dated(
    store: &mut Store,
    scope: Scope,
    title: &str,
    start: Option<&str>,
    due: Option<&str>,
) -> Id {
    store
        .create_task(NewTask {
            scope,
            title: title.into(),
            start_date: start.map(d),
            due_date: due.map(d),
            ..Default::default()
        })
        .unwrap()
        .id
}

fn titles(store: &Store, ids: &[Id]) -> Vec<String> {
    ids.iter().map(|i| store.task(*i).unwrap().title).collect()
}

fn week_ids(store: &Store, scope: Option<Scope>, day: &str) -> Vec<Id> {
    store
        .calendar_week(scope, d(day))
        .unwrap()
        .iter()
        .map(|i| i.task_id)
        .collect()
}

#[test]
fn week_starts_monday() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let g = Scope::General;
    let sun_before = dated(&mut store, g, "dom 6", None, Some("2026-12-06"));
    let mon = dated(&mut store, g, "lun 7", None, Some("2026-12-07"));
    let sun = dated(&mut store, g, "dom 13", None, Some("2026-12-13"));
    let mon_after = dated(&mut store, g, "lun 14", None, Some("2026-12-14"));
    let ids = week_ids(&store, None, "2026-12-13");
    assert!(ids.contains(&mon) && ids.contains(&sun));
    assert!(!ids.contains(&sun_before) && !ids.contains(&mon_after));
    // Any day of the week gives the same week.
    assert_eq!(ids, week_ids(&store, None, "2026-12-07"));
}

#[test]
fn week_across_year_boundary() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let g = Scope::General;
    let a = dated(&mut store, g, "28 dic", None, Some("2026-12-28"));
    let b = dated(&mut store, g, "3 ene", None, Some("2027-01-03"));
    let out = dated(&mut store, g, "4 ene", None, Some("2027-01-04"));
    let ids = week_ids(&store, None, "2026-12-31");
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&a) && ids.contains(&b) && !ids.contains(&out));
}

#[test]
fn range_task_is_bar_and_single_dates_are_one_day() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let g = Scope::General;
    let bar = dated(
        &mut store,
        g,
        "barra",
        Some("2026-12-02"),
        Some("2026-12-09"),
    );
    let only_due = dated(&mut store, g, "fin", None, Some("2026-12-10"));
    let only_start = dated(&mut store, g, "inicio", Some("2026-12-11"), None);
    let none = dated(&mut store, g, "sin fechas", None, None);
    let items = store.calendar_week(None, d("2026-12-09")).unwrap();
    assert_eq!(items.len(), 3);
    let get = |id: Id| items.iter().find(|i| i.task_id == id).unwrap();
    assert_eq!(
        (get(bar).from, get(bar).to),
        (d("2026-12-02"), d("2026-12-09"))
    );
    assert_eq!(
        (get(only_due).from, get(only_due).to),
        (d("2026-12-10"), d("2026-12-10"))
    );
    assert_eq!(
        (get(only_start).from, get(only_start).to),
        (d("2026-12-11"), d("2026-12-11"))
    );
    assert!(items.iter().all(|i| i.task_id != none));
    assert_eq!(get(bar).title, "barra");
    assert_eq!(get(bar).scope, g);
    assert!(!get(bar).done);
}

#[test]
fn calendar_excludes_archived_and_marks_done() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let p = project(&mut store, "CX");
    let phases = store.phases(p).unwrap();
    store
        .update_phase(
            phases.last().unwrap().id,
            PhasePatch {
                done: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
    let open_t = dated(&mut store, p, "abierta", None, Some("2026-12-09"));
    let done_t = store
        .create_task(NewTask {
            scope: p,
            title: "hecha".into(),
            phase_id: Some(phases.last().unwrap().id),
            due_date: Some(d("2026-12-09")),
            ..Default::default()
        })
        .unwrap()
        .id;
    let arch = dated(&mut store, p, "archivada", None, Some("2026-12-09"));
    store.archive_task(arch, true).unwrap();
    let items = store.calendar_week(Some(p), d("2026-12-09")).unwrap();
    assert_eq!(items.len(), 2);
    assert!(!items.iter().find(|i| i.task_id == open_t).unwrap().done);
    assert!(items.iter().find(|i| i.task_id == done_t).unwrap().done);
    // Archived project is hidden everywhere.
    store
        .archive_project(match p {
            Scope::Project(id) => id,
            _ => unreachable!(),
        })
        .unwrap();
    assert!(store
        .calendar_week(None, d("2026-12-09"))
        .unwrap()
        .is_empty());
    assert!(store
        .calendar_week(Some(p), d("2026-12-09"))
        .unwrap()
        .is_empty());
}

#[test]
fn this_week_includes_overdue_open_not_overdue_done() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let p = project(&mut store, "CX");
    let phases = store.phases(p).unwrap();
    let done_phase = phases.last().unwrap().id;
    store
        .update_phase(
            done_phase,
            PhasePatch {
                done: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
    let overdue_open = dated(&mut store, p, "vencida abierta", None, Some("2026-11-20"));
    let overdue_done = store
        .create_task(NewTask {
            scope: p,
            title: "vencida hecha".into(),
            phase_id: Some(done_phase),
            due_date: Some(d("2026-11-20")),
            ..Default::default()
        })
        .unwrap()
        .id;
    let in_week = dated(
        &mut store,
        p,
        "en semana",
        Some("2026-12-01"),
        Some("2026-12-08"),
    );
    let future = dated(&mut store, p, "futura", None, Some("2026-12-20"));
    let undated = dated(&mut store, p, "sin fecha", None, None);
    let q = TaskQuery {
        scope: Some(p),
        this_week_of: Some(d("2026-12-09")),
        ..Default::default()
    };
    let got: Vec<Id> = store.list_tasks(&q).unwrap().iter().map(|t| t.id).collect();
    assert!(got.contains(&overdue_open) && got.contains(&in_week));
    assert!(!got.contains(&overdue_done) && !got.contains(&future) && !got.contains(&undated));
}

#[test]
fn summary_next_task_prefers_due_then_priority() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let p = project(&mut store, "CX");
    let phases = store.phases(p).unwrap();
    store
        .update_phase(
            phases.last().unwrap().id,
            PhasePatch {
                done: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
    let low = store
        .create_task(NewTask {
            scope: p,
            title: "baja".into(),
            priority: Priority::Low,
            ..Default::default()
        })
        .unwrap()
        .id;
    let urgent = store
        .create_task(NewTask {
            scope: p,
            title: "urgente".into(),
            priority: Priority::Urgent,
            ..Default::default()
        })
        .unwrap()
        .id;
    let urgent2 = store
        .create_task(NewTask {
            scope: p,
            title: "urgente 2".into(),
            priority: Priority::Urgent,
            ..Default::default()
        })
        .unwrap()
        .id;
    store
        .create_task(NewTask {
            scope: p,
            title: "hecha".into(),
            phase_id: Some(phases.last().unwrap().id),
            due_date: Some(d("2026-12-01")),
            ..Default::default()
        })
        .unwrap();
    let s = store.project_summary(p, d("2026-12-09")).unwrap();
    assert_eq!((s.open, s.done, s.total), (3, 1, 4));
    assert_eq!(
        s.next_task,
        Some(urgent),
        "no dates: highest priority, then lowest sort"
    );
    let _ = (low, urgent2);

    let dated_low = dated(&mut store, p, "con fecha", None, Some("2026-12-30"));
    let earlier = dated(&mut store, p, "antes", None, Some("2026-12-12"));
    store
        .update_task(
            urgent,
            TaskPatch {
                priority: Some(Priority::Urgent),
                ..Default::default()
            },
        )
        .unwrap();
    let s = store.project_summary(p, d("2026-12-09")).unwrap();
    assert_eq!(s.next_task, Some(earlier));
    assert_eq!(s.due_this_week, 1);
    let _ = dated_low;
}

#[test]
fn filter_by_label_name_across_projects() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let a = project(&mut store, "AA");
    let b = project(&mut store, "BB");
    let la = store.create_label(a, "Urgente", "#FF0000").unwrap();
    let lb = store.create_label(b, "urgente", "#00FF00").unwrap();
    let lb2 = store.create_label(b, "Backend", "#00FF00").unwrap();
    let mk = |store: &mut Store, scope, title: &str, labels: Vec<Id>| {
        store
            .create_task(NewTask {
                scope,
                title: title.into(),
                label_ids: labels,
                ..Default::default()
            })
            .unwrap()
            .id
    };
    let ta = mk(&mut store, a, "A urgente", vec![la.id]);
    let tb = mk(&mut store, b, "B urgente", vec![lb.id]);
    let tb2 = mk(&mut store, b, "B ambas", vec![lb.id, lb2.id]);
    mk(&mut store, b, "B backend", vec![lb2.id]);
    mk(&mut store, Scope::General, "G nada", vec![]);

    let q = TaskQuery {
        label_names: vec!["  URGENTE ".into()],
        ..Default::default()
    };
    let got: Vec<Id> = store.list_tasks(&q).unwrap().iter().map(|t| t.id).collect();
    assert_eq!(got, vec![ta, tb, tb2], "scopes in list_projects order");

    let q = TaskQuery {
        label_names: vec!["urgente".into(), "BACKEND".into()],
        ..Default::default()
    };
    let got: Vec<Id> = store.list_tasks(&q).unwrap().iter().map(|t| t.id).collect();
    assert_eq!(got, vec![tb2]);

    let q = TaskQuery {
        label_names: vec!["inexistente".into()],
        ..Default::default()
    };
    assert!(store.list_tasks(&q).unwrap().is_empty());
    let q = TaskQuery {
        scope: Some(a),
        label_names: vec!["backend".into()],
        ..Default::default()
    };
    assert!(store.list_tasks(&q).unwrap().is_empty());
}

#[test]
fn list_tasks_filters_and_ordering() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let p = project(&mut store, "CX");
    let g1 = dated(&mut store, Scope::General, "g1", None, None);
    let p1 = dated(&mut store, p, "p1", None, None);
    let p2 = dated(&mut store, p, "p2", None, None);
    let phases = store.phases(p).unwrap();
    store
        .move_task(
            p1,
            strata_core::MoveTo {
                phase_id: phases[1].id,
                before: None,
            },
            true,
        )
        .unwrap();
    store
        .update_task(
            p2,
            TaskPatch {
                pinned: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
    let all: Vec<Id> = store
        .list_tasks(&TaskQuery::default())
        .unwrap()
        .iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(all, vec![g1, p2, p1], "General, then phase order");
    assert_eq!(titles(&store, &all), ["g1", "p2", "p1"]);
    let pinned = store
        .list_tasks(&TaskQuery {
            pinned_only: true,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(pinned.len(), 1);
    let by_phase = store
        .list_tasks(&TaskQuery {
            phase_id: Some(phases[1].id),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(by_phase.len(), 1);
    // Archived tasks / projects.
    store.archive_task(p2, true).unwrap();
    assert_eq!(store.list_tasks(&TaskQuery::default()).unwrap().len(), 2);
    let inc = TaskQuery {
        include_archived: true,
        ..Default::default()
    };
    assert_eq!(store.list_tasks(&inc).unwrap().len(), 3);
    let Scope::Project(pid) = p else {
        unreachable!()
    };
    store.archive_project(pid).unwrap();
    assert_eq!(store.list_tasks(&TaskQuery::default()).unwrap().len(), 1);
    assert_eq!(store.list_tasks(&inc).unwrap().len(), 3);
}

#[test]
fn unscheduled_lists_open_undated_unarchived() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let p = project(&mut store, "CX");
    let phases = store.phases(p).unwrap();
    store
        .update_phase(
            phases.last().unwrap().id,
            PhasePatch {
                done: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
    let u = dated(&mut store, p, "sin fecha", None, None);
    dated(&mut store, p, "con fecha", None, Some("2026-12-09"));
    let a = dated(&mut store, p, "archivada", None, None);
    store.archive_task(a, true).unwrap();
    store
        .create_task(NewTask {
            scope: p,
            title: "hecha".into(),
            phase_id: Some(phases.last().unwrap().id),
            ..Default::default()
        })
        .unwrap();
    let g = dated(&mut store, Scope::General, "g", None, None);
    let got: Vec<Id> = store
        .unscheduled(Some(p))
        .unwrap()
        .iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(got, vec![u]);
    let got: Vec<Id> = store
        .unscheduled(None)
        .unwrap()
        .iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(got, vec![g, u]);
}

#[test]
#[ignore]
fn perf_10k_tasks() {
    use std::time::Instant;
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let mut scopes = Vec::new();
    for i in 0..100 {
        scopes.push(project(
            &mut store,
            &format!(
                "P{}{}",
                (b'A' + (i / 26) as u8) as char,
                (b'A' + (i % 26) as u8) as char
            ),
        ));
    }
    let t0 = Instant::now();
    {
        // Bulk insert through a second connection: 10k separate undoable writes are not the point.
        let mut conn = rusqlite::Connection::open(dir.path().join("strata.db")).unwrap();
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        let tx = conn.transaction().unwrap();
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO tasks (id, scope, number, title, phase_id, sort, priority,
                        label_ids, start_date, due_date, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '[]', ?8, ?9,
                        '2026-12-01T00:00:00.000Z', '2026-12-01T00:00:00.000Z')",
                )
                .unwrap();
            for scope in &scopes {
                let phases = store.phases(*scope).unwrap();
                for n in 0..100usize {
                    let day = 1 + (n % 28);
                    let due = format!("2026-12-{day:02}");
                    let start = (n % 3 == 0).then(|| format!("2026-11-{:02}", 1 + n % 28));
                    stmt.execute(rusqlite::params![
                        Id::new().to_string(),
                        scope.to_string(),
                        n as i64 + 1,
                        format!("Tarea {n}"),
                        phases[n % phases.len()].id.to_string(),
                        n as f64,
                        (n % 5) as i64,
                        start,
                        due,
                    ])
                    .unwrap();
                }
            }
        }
        tx.commit().unwrap();
    }
    println!("seed 10k tasks: {:?}", t0.elapsed());

    let mut worst_list = std::time::Duration::ZERO;
    let mut worst_cal = std::time::Duration::ZERO;
    let mut worst_cal_all = std::time::Duration::ZERO;
    for scope in scopes.iter().take(20) {
        let t = Instant::now();
        let got = store
            .list_tasks(&TaskQuery {
                scope: Some(*scope),
                ..Default::default()
            })
            .unwrap();
        worst_list = worst_list.max(t.elapsed());
        assert_eq!(got.len(), 100);
        let t = Instant::now();
        store.calendar_week(Some(*scope), d("2026-12-09")).unwrap();
        worst_cal = worst_cal.max(t.elapsed());
    }
    let t = Instant::now();
    let items = store.calendar_week(None, d("2026-12-09")).unwrap();
    worst_cal_all = worst_cal_all.max(t.elapsed());
    assert!(!items.is_empty());
    let t = Instant::now();
    let all = store.list_tasks(&TaskQuery::default()).unwrap();
    let all_t = t.elapsed();
    assert_eq!(all.len(), 10_000);
    println!(
        "list_tasks(scope) worst {worst_list:?}; calendar_week(scope) worst {worst_cal:?}; \
         calendar_week(all) {worst_cal_all:?}; list_tasks(all 10k) {all_t:?}"
    );
    let limit = std::time::Duration::from_millis(50);
    assert!(worst_list < limit, "list_tasks(scope) {worst_list:?}");
    assert!(worst_cal < limit, "calendar_week(scope) {worst_cal:?}");
    assert!(
        worst_cal_all < limit,
        "calendar_week(all) {worst_cal_all:?}"
    );
}

#[test]
fn week_queries_at_the_edges_of_the_calendar_never_panic() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let scope = project(&mut store, "CX");
    for day in [NaiveDate::MAX, NaiveDate::MIN] {
        assert!(store.calendar_week(None, day).is_err());
        assert!(store.project_summary(scope, day).is_err());
        let q = TaskQuery {
            this_week_of: Some(day),
            ..Default::default()
        };
        assert!(store.list_tasks(&q).is_err());
    }
}

#[test]
fn task_stats_counts() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let g = Scope::General;
    let a = dated(&mut store, g, "A", None, None);
    let b = dated(&mut store, g, "B", None, None);
    let empty = dated(&mut store, g, "Empty", None, None);
    for text in ["x", "y", "z"] {
        store.add_checklist_item(a, text).unwrap();
    }
    let first = store.checklist(a).unwrap()[0].id;
    store.set_checklist_done(first, true).unwrap();
    store
        .add_dependency(a, strata_core::NewDependency::Task { task_id: b })
        .unwrap();
    store
        .add_dependency(
            a,
            strata_core::NewDependency::External { text: "ext".into() },
        )
        .unwrap();
    let done = store.phases(g).unwrap().iter().find(|p| p.done).unwrap().id;
    store
        .move_task(
            b,
            strata_core::MoveTo {
                phase_id: done,
                before: None,
            },
            false,
        )
        .unwrap();
    let stats = store.task_stats(&[empty, a]).unwrap();
    assert_eq!(stats.len(), 2);
    assert_eq!(stats[0].task_id, empty);
    assert_eq!(
        (
            stats[0].checklist_done,
            stats[0].checklist_total,
            stats[0].pending_dependencies
        ),
        (0, 0, 0)
    );
    assert_eq!(stats[1].task_id, a);
    assert_eq!(
        (
            stats[1].checklist_done,
            stats[1].checklist_total,
            stats[1].pending_dependencies
        ),
        (1, 3, 1)
    );
}

#[test]
fn task_stats_scales() {
    use std::time::Instant;
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let mut ids = Vec::new();
    {
        let mut scopes = Vec::new();
        for i in 0..100 {
            scopes.push(project(
                &mut store,
                &format!(
                    "P{}{}",
                    (b'A' + (i / 26) as u8) as char,
                    (b'A' + (i % 26) as u8) as char
                ),
            ));
        }
        let mut conn = rusqlite::Connection::open(dir.path().join("strata.db")).unwrap();
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        let tx = conn.transaction().unwrap();
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO tasks (id, scope, number, title, phase_id, sort, priority,
                        label_ids, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, '[]',
                        '2026-12-01T00:00:00.000Z', '2026-12-01T00:00:00.000Z')",
                )
                .unwrap();
            let mut item = tx
                .prepare(
                    "INSERT INTO checklist_items (id, task_id, text, done, sort)
                     VALUES (?1, ?2, 'x', ?3, ?4)",
                )
                .unwrap();
            let mut dep = tx
                .prepare(
                    "INSERT INTO dependencies (id, task_id, kind, text, resolved_manual, sort)
                     VALUES (?1, ?2, 'external', 'e', 0, 0)",
                )
                .unwrap();
            for scope in &scopes {
                let phases = store.phases(*scope).unwrap();
                for n in 0..100usize {
                    let id = Id::new();
                    stmt.execute(rusqlite::params![
                        id.to_string(),
                        scope.to_string(),
                        n as i64 + 1,
                        format!("Tarea {n}"),
                        phases[0].id.to_string(),
                        n as f64,
                    ])
                    .unwrap();
                    item.execute(rusqlite::params![
                        Id::new().to_string(),
                        id.to_string(),
                        (n % 2) as i64,
                        0.0
                    ])
                    .unwrap();
                    dep.execute(rusqlite::params![Id::new().to_string(), id.to_string()])
                        .unwrap();
                    ids.push(id);
                }
            }
        }
        tx.commit().unwrap();
    }
    assert_eq!(ids.len(), 10_000);
    let t = Instant::now();
    let stats = store.task_stats(&ids).unwrap();
    let took = t.elapsed();
    assert_eq!(stats.len(), 10_000);
    assert!(stats
        .iter()
        .all(|s| s.checklist_total == 1 && s.pending_dependencies == 1));
    assert!(
        took < std::time::Duration::from_secs(1),
        "task_stats {took:?}"
    );
}
