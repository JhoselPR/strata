use chrono::NaiveDate;
use strata_core::{
    parse_quick_add, Error, NewCollection, NewProject, Origin, Priority, QuickAdd, Scope, Store,
};

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn today() -> NaiveDate {
    d(2026, 12, 9) // Wednesday
}

fn open(dir: &tempfile::TempDir) -> Store {
    // These tests name phases in Spanish.
    Store::open_with_locale(dir.path(), Origin::User, Some(strata_core::Locale::Es)).unwrap()
}

#[test]
fn full_example() {
    let q = parse_quick_add("Revisar webhook #bug !alta @ana ^vie >Revisión", today());
    assert_eq!(q.title, "Revisar webhook");
    assert_eq!(q.labels, vec!["bug"]);
    assert_eq!(q.priority, Some(Priority::High));
    assert_eq!(q.assignee.as_deref(), Some("ana"));
    assert_eq!(q.due, Some(d(2026, 12, 11)));
    assert_eq!(q.phase.as_deref(), Some("Revisión"));
}

#[test]
fn weekday_today_counts() {
    assert_eq!(parse_quick_add("x ^mie", today()).due, Some(today()));
    assert_eq!(parse_quick_add("x ^MIÉ", today()).due, Some(today()));
    assert_eq!(
        parse_quick_add("x ^mar", today()).due,
        Some(d(2026, 12, 15))
    );
}

#[test]
fn keyword_dates() {
    assert_eq!(parse_quick_add("x ^hoy", today()).due, Some(today()));
    assert_eq!(
        parse_quick_add("x ^mañana", today()).due,
        Some(d(2026, 12, 10))
    );
    assert_eq!(
        parse_quick_add("x ^manana", today()).due,
        Some(d(2026, 12, 10))
    );
    assert_eq!(
        parse_quick_add("x ^2027-03-04", today()).due,
        Some(d(2027, 3, 4))
    );
    assert_eq!(
        parse_quick_add("x ^20/12", today()).due,
        Some(d(2026, 12, 20))
    );
}

#[test]
fn past_day_month_rolls_to_next_year() {
    assert_eq!(
        parse_quick_add("x ^05/01", today()).due,
        Some(d(2027, 1, 5))
    );
}

#[test]
fn quoted_phase_with_spaces() {
    let q = parse_quick_add("Tarea >\"En revisión final\" #a", today());
    assert_eq!(q.phase.as_deref(), Some("En revisión final"));
    assert_eq!(q.title, "Tarea");
    assert_eq!(q.labels, vec!["a"]);
    let q = parse_quick_add("Tarea >\"Hecho\"", today());
    assert_eq!(q.phase.as_deref(), Some("Hecho"));
}

#[test]
fn unterminated_quote_stays_in_title() {
    let q = parse_quick_add("Tarea >\"En revisión", today());
    assert_eq!(q.phase, None);
    assert_eq!(q.title, "Tarea >\"En revisión");
}

#[test]
fn lone_symbols_stay_in_title() {
    for s in [
        "Precio # 3 !",
        "a @ b > c ^ d",
        "x #",
        "x @",
        "x >",
        "x ^",
        "x !",
    ] {
        let q = parse_quick_add(s, today());
        assert_eq!(q.title, s);
        assert_eq!(
            q,
            strata_core::QuickAdd {
                title: s.into(),
                ..Default::default()
            }
        );
    }
}

#[test]
fn invalid_values_stay_in_title() {
    let q = parse_quick_add("a ^31/02 b ^xyz c !foo", today());
    assert_eq!(q.title, "a ^31/02 b ^xyz c !foo");
    assert_eq!(q.due, None);
    assert_eq!(q.priority, None);
}

#[test]
fn repeats_last_wins_and_labels_dedupe() {
    let q = parse_quick_add(
        "t !baja !URGENTE @ana @Bea ^hoy ^vie >A >B #Bug #bug #BUG #x",
        today(),
    );
    assert_eq!(q.title, "t");
    assert_eq!(q.priority, Some(Priority::Urgent));
    assert_eq!(q.assignee.as_deref(), Some("Bea"));
    assert_eq!(q.due, Some(d(2026, 12, 11)));
    assert_eq!(q.phase.as_deref(), Some("B"));
    assert_eq!(q.labels, vec!["Bug", "x"]);
}

#[test]
fn whitespace_collapsed() {
    let q = parse_quick_add("  uno   dos \t #a   tres  ", today());
    assert_eq!(q.title, "uno dos tres");
}

#[test]
fn phase_prefix_matches_without_accents() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    s.create_phase(Scope::General, "Revisión del cliente", "#3B82F6")
        .unwrap();
    let want = s.phases(Scope::General).unwrap();
    let target = want
        .iter()
        .find(|p| p.name == "Revisión del cliente")
        .unwrap()
        .id;
    let q = parse_quick_add("x >revis", today());
    let r = s.preview_quick_add(Scope::General, &q).unwrap();
    assert_eq!(r.task.phase_id, Some(target));
    assert!(r.unresolved.is_empty());
    let q = parse_quick_add("x >nada", today());
    let r = s.preview_quick_add(Scope::General, &q).unwrap();
    assert_eq!(r.task.phase_id, None);
    assert_eq!(r.unresolved, vec!["nada"]);
}

#[test]
fn unknown_person_is_unresolved_and_labels_listed_not_created() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let existing = s.create_label(Scope::General, "Bug", "#EF4444").unwrap();
    let ana = s.create_person("Ana", "#10B981").unwrap();
    let q = parse_quick_add("t #bug #nueva @zed", today());
    let r = s.preview_quick_add(Scope::General, &q).unwrap();
    assert_eq!(r.unresolved, vec!["zed"]);
    assert_eq!(r.task.assignee_id, None);
    assert_eq!(s.list_labels(Scope::General).unwrap().len(), 1);
    assert_eq!(r.task.label_ids, vec![existing.id]);
    assert_eq!(r.labels_to_create, vec!["nueva"]);
    let q = parse_quick_add("t @ANA", today());
    assert_eq!(
        s.preview_quick_add(Scope::General, &q)
            .unwrap()
            .task
            .assignee_id,
        Some(ana.id)
    );
}

#[test]
fn preview_of_archived_project_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let q = parse_quick_add("t #a #b", today());

    let c = s
        .create_collection(NewCollection {
            name: "C".into(),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap();
    let p = s
        .create_project(NewProject {
            collection_id: c.id,
            name: "P".into(),
            key: "PP".into(),
            symbol: "rocket".into(),
        })
        .unwrap();
    s.archive_project(p.id).unwrap();
    let r = s.preview_quick_add(Scope::Project(p.id), &q);
    assert!(matches!(r, Err(Error::Archived)));
}

#[test]
fn quick_add_creates_task_and_labels_as_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let existing = s.create_label(Scope::General, "Bug", "#EF4444").unwrap();
    let q = parse_quick_add("Revisar #bug #nueva !alta @zed ^hoy >nada", today());
    let (task, unresolved) = s.quick_add(Scope::General, &q).unwrap();
    assert_eq!(task.title, "Revisar");
    assert_eq!(task.priority, Priority::High);
    assert_eq!(task.due_date, Some(today()));
    assert_eq!(unresolved, vec!["zed", "nada"]);
    assert_eq!(task.phase_id, s.phases(Scope::General).unwrap()[0].id);
    let labels = s.list_labels(Scope::General).unwrap();
    assert_eq!(labels.len(), 2);
    assert_eq!(task.label_ids.len(), 2);
    assert_eq!(task.label_ids[0], existing.id);
    assert_eq!(s.task(task.id).unwrap(), task);

    // One ⌘Z removes the task and the label it created.
    assert_eq!(s.undo().unwrap().as_deref(), Some("task.quick_add"));
    assert!(matches!(s.task(task.id), Err(Error::NotFound { .. })));
    assert_eq!(
        s.list_labels(Scope::General).unwrap(),
        vec![existing.clone()]
    );
    // The next undo is the label created by hand.
    assert_eq!(s.undo().unwrap().as_deref(), Some("label.create"));
}

#[test]
fn quick_add_without_title_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let q = parse_quick_add("  #nueva !alta  ", today());
    assert!(matches!(
        s.quick_add(Scope::General, &q),
        Err(Error::Validation(_))
    ));
    assert!(s.list_labels(Scope::General).unwrap().is_empty());
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn trailing_punctuation_is_not_part_of_values() {
    let q = parse_quick_add("Llamar a #bug. @ana, >revisión! #ui?! #. y", today());
    assert_eq!(q.labels, vec!["bug", "ui"]);
    assert_eq!(q.assignee.as_deref(), Some("ana"));
    assert_eq!(q.phase.as_deref(), Some("revisión"));
    assert_eq!(q.title, "Llamar a #. y");
    let q = parse_quick_add("x @ana; >hecho: #a:b", today());
    assert_eq!(q.assignee.as_deref(), Some("ana"));
    assert_eq!(q.phase.as_deref(), Some("hecho"));
    assert_eq!(q.labels, vec!["a:b"]);
}

#[test]
fn out_of_range_dates_stay_in_title() {
    let q = parse_quick_add("x ^2300-01-01 ^1899-12-31", today());
    assert_eq!(q.due, None);
    assert_eq!(q.title, "x ^2300-01-01 ^1899-12-31");
    assert_eq!(
        parse_quick_add("x ^2200-12-31", today()).due,
        Some(d(2200, 12, 31))
    );
    // Relative dates near the edges of chrono's range never panic.
    let q = parse_quick_add("x ^mañana", NaiveDate::MAX);
    assert_eq!((q.due, q.title.as_str()), (None, "x ^mañana"));
    assert_eq!(parse_quick_add("x ^vie", NaiveDate::MAX).due, None);
    assert_eq!(parse_quick_add("x ^hoy", NaiveDate::MAX).due, None);
}

#[test]
fn preview_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    s.create_label(Scope::General, "Bug", "#EF4444").unwrap();
    let q = parse_quick_add("t #bug #nueva #NUEVA", today());
    let r = s.preview_quick_add(Scope::General, &q).unwrap();
    assert_eq!(r.labels_to_create, vec!["nueva"]);
    assert_eq!(r.task.label_ids.len(), 1);
    assert_eq!(s.list_labels(Scope::General).unwrap().len(), 1);
    // The only undoable step is still the label created above.
    assert_eq!(s.undo().unwrap().as_deref(), Some("label.create"));
    assert!(s.undo().unwrap().is_none());
}

#[test]
fn preview_matches_quick_add_result() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    s.create_phase(Scope::General, "Revisión", "#3B82F6")
        .unwrap();
    let ana = s.create_person("Ana", "#10B981").unwrap();
    let bug = s.create_label(Scope::General, "Bug", "#EF4444").unwrap();
    let q = parse_quick_add("t #bug #x !alta @ana ^vie >revis", today());
    let r = s.preview_quick_add(Scope::General, &q).unwrap();
    let (task, unresolved) = s.quick_add(Scope::General, &q).unwrap();
    assert_eq!(task.phase_id, r.task.phase_id.unwrap());
    assert_eq!(Some(task.assignee_id.unwrap()), r.task.assignee_id);
    assert_eq!(r.task.assignee_id, Some(ana.id));
    assert_eq!(task.priority, r.task.priority);
    assert_eq!(task.due_date, r.task.due_date);
    assert_eq!(unresolved, r.unresolved);
    assert_eq!(r.task.label_ids, vec![bug.id]);
    assert_eq!(r.labels_to_create, vec!["x"]);
    let labels = s.list_labels(Scope::General).unwrap();
    let created: Vec<_> = labels.iter().filter(|l| l.id != bug.id).collect();
    assert_eq!(
        created.iter().map(|l| l.name.clone()).collect::<Vec<_>>(),
        r.labels_to_create
    );
    // Typed order: existing "bug" first, then the label created for "x".
    assert_eq!(task.label_ids, vec![bug.id, created[0].id]);
}

#[test]
fn quick_add_rejects_out_of_range_due() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let q = QuickAdd {
        title: "t".into(),
        labels: vec!["nueva".into()],
        due: Some(d(2300, 1, 1)),
        ..Default::default()
    };
    assert!(matches!(
        s.quick_add(Scope::General, &q),
        Err(Error::Validation(_))
    ));
    assert!(s.list_labels(Scope::General).unwrap().is_empty());
    assert!(s.undo().unwrap().is_none());
}
