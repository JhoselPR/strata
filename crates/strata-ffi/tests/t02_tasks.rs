use std::sync::Arc;

use strata_core::{Origin, PhaseRules, Store};
use strata_ffi::*;

fn store() -> (tempfile::TempDir, Arc<StrataStore>) {
    let dir = tempfile::tempdir().unwrap();
    let s = StrataStore::open(dir.path().to_string_lossy().into_owned(), None).unwrap();
    (dir, s)
}

fn task(s: &StrataStore, title: &str) -> TaskRecord {
    s.create_task(None, title.into(), None, String::new()).unwrap()
}

#[test]
fn create_list_and_move() {
    let (_d, s) = store();
    let a = task(&s, "A");
    let b = task(&s, "B");
    let phases = s.phases(None).unwrap();
    assert!(phases.len() >= 2);
    let listed = s.list_tasks(None, false, false).unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(a.display_id, "GEN-1");
    assert_eq!(b.display_id, "GEN-2");
    assert!(listed.iter().all(|t| t.phase_id == phases[0].id && t.scope.is_none()));
    let moved = s.move_task(a.id.clone(), phases[1].id.clone(), None, false).unwrap();
    assert_eq!(moved.phase_id, phases[1].id);
    assert_eq!(s.task(b.id).unwrap().phase_id, phases[0].id);
}

#[test]
fn rule_violation_then_force() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_string_lossy().into_owned();
    let s = StrataStore::open(path.clone(), None).unwrap();
    let phases = s.phases(None).unwrap();
    let t = task(&s, "A");
    drop(s);
    {
        let mut core = Store::open(dir.path(), Origin::User).unwrap();
        let first: strata_core::Id = phases[0].id.parse().unwrap();
        let second: strata_core::Id = phases[1].id.parse().unwrap();
        let rules = PhaseRules { only_from: vec![second], ..Default::default() };
        core.set_phase_rules(first, rules).unwrap();
    }
    let s = StrataStore::open(path, None).unwrap();
    // The first phase accepts tasks only from the second; move out to the third, then back.
    s.move_task(t.id.clone(), phases[2].id.clone(), None, false).unwrap();
    let err = s.move_task(t.id.clone(), phases[0].id.clone(), None, false).unwrap_err();
    assert!(matches!(err, StrataError::RuleViolation { .. }), "{err:?}");
    let moved = s.move_task(t.id.clone(), phases[0].id.clone(), None, true).unwrap();
    assert_eq!(moved.phase_id, phases[0].id);
}

#[test]
fn card_counts_travel() {
    let (_d, s) = store();
    let a = task(&s, "A");
    let b = task(&s, "B");
    let i1 = s.add_checklist_item(a.id.clone(), "one".into()).unwrap();
    s.add_checklist_item(a.id.clone(), "two".into()).unwrap();
    s.set_checklist_done(i1.id, true).unwrap();
    s.add_dependency(a.id.clone(), NewDependencyRecord::External { text: "vendor".into() })
        .unwrap();
    s.add_dependency(a.id.clone(), NewDependencyRecord::Task { task_id: b.id.clone() }).unwrap();
    let listed = s.list_tasks(None, false, false).unwrap();
    let a = listed.iter().find(|t| t.id == a.id).unwrap();
    assert_eq!((a.checklist_done, a.checklist_total, a.pending_dependencies), (1, 2, 2));
    let b = listed.iter().find(|t| t.id == b.id).unwrap();
    assert_eq!((b.checklist_done, b.checklist_total, b.pending_dependencies), (0, 0, 0));
    let deps = s.dependencies(a.id.clone()).unwrap();
    assert_eq!(deps.len(), 2);
    assert_eq!(deps[1].kind, DependencyKindRecord::Task);
    assert!(deps[1].label.contains("GEN-2"), "{}", deps[1].label);
}

#[test]
fn setters_are_one_step_each() {
    let (_d, s) = store();
    let t = task(&s, "A");
    let id = t.id.clone();
    let label = s.create_label(None, "bug".into(), "#cc3333".into()).unwrap();
    let person = s.create_person("Ana".into(), "#3366cc".into()).unwrap();

    assert_eq!(s.set_task_title(id.clone(), "B".into()).unwrap().title, "B");
    s.undo().unwrap();
    assert_eq!(s.task(id.clone()).unwrap().title, "A");

    assert_eq!(s.set_task_description(id.clone(), "d".into()).unwrap().description_md, "d");
    s.undo().unwrap();
    assert_eq!(s.task(id.clone()).unwrap().description_md, "");

    assert_eq!(s.set_task_priority(id.clone(), 4).unwrap().priority, 4);
    s.undo().unwrap();
    assert_eq!(s.task(id.clone()).unwrap().priority, 0);
    assert!(matches!(
        s.set_task_priority(id.clone(), 9),
        Err(StrataError::Validation { ref code, .. }) if code == "priority.invalid"
            && invalid_codes().contains(code)
    ));

    assert_eq!(
        s.set_task_labels(id.clone(), vec![label.id.clone()]).unwrap().label_ids,
        vec![label.id.clone()]
    );
    s.undo().unwrap();
    assert!(s.task(id.clone()).unwrap().label_ids.is_empty());

    let r = s.set_task_assignee(id.clone(), Some(person.id.clone())).unwrap();
    assert_eq!(r.assignee_id.as_deref(), Some(person.id.as_str()));
    s.undo().unwrap();
    assert_eq!(s.task(id.clone()).unwrap().assignee_id, None);

    let r = s
        .set_task_dates(id.clone(), Some("2026-12-01".into()), Some("2026-12-10".into()))
        .unwrap();
    assert_eq!((r.start_date.as_deref(), r.due_date.as_deref()), (Some("2026-12-01"), Some("2026-12-10")));
    s.undo().unwrap();
    let r = s.task(id.clone()).unwrap();
    assert_eq!((r.start_date, r.due_date), (None, None));

    assert!(s.set_task_pinned(id.clone(), true).unwrap().pinned);
    assert_eq!(s.list_tasks(None, false, true).unwrap().len(), 1);
    s.undo().unwrap();
    assert!(!s.task(id).unwrap().pinned);
}

#[test]
fn archived_tasks_and_delete() {
    let (_d, s) = store();
    let t = task(&s, "A");
    assert!(matches!(
        s.delete_task_permanently(t.id.clone()),
        Err(StrataError::NotArchived)
    ));
    assert!(s.archive_task(t.id.clone(), true).unwrap().archived);
    assert!(s.list_tasks(None, true, false).unwrap().is_empty());
    let archived = s.list_archived_tasks(None).unwrap();
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].display_id, "GEN-1");
    s.delete_task_permanently(t.id.clone()).unwrap();
    assert!(s.list_archived_tasks(None).unwrap().is_empty());
}

#[test]
fn history_travels() {
    let (_d, s) = store();
    let t = task(&s, "A");
    s.set_task_title(t.id.clone(), "B".into()).unwrap();
    let h = s.task_history(t.id.clone()).unwrap();
    let e = h.iter().find(|e| e.field == "title").expect("title event");
    assert_eq!(e.origin, "user");
    assert_eq!(e.entity_id, t.id);
    assert_eq!(e.new_json.as_deref(), Some("\"B\""));
    assert!(e.at.contains('T'));
}

#[test]
fn project_tasks_and_cycle() {
    let (_d, s) = store();
    let c = s.create_collection("W".into(), "folder".into(), "#336699".into()).unwrap();
    let p = s.create_project(c.id, "Web".into(), "WEB".into(), "globe".into()).unwrap();
    let a = s.create_task(Some(p.id.clone()), "A".into(), None, String::new()).unwrap();
    let b = s.create_task(Some(p.id.clone()), "B".into(), None, String::new()).unwrap();
    assert_eq!(a.display_id, "WEB-1");
    s.add_dependency(b.id.clone(), NewDependencyRecord::Task { task_id: a.id.clone() }).unwrap();
    assert!(matches!(
        s.add_dependency(a.id.clone(), NewDependencyRecord::Task { task_id: b.id.clone() }),
        Err(StrataError::DependencyCycle)
    ));
    assert_eq!(s.list_tasks(Some(p.id), false, false).unwrap().len(), 2);
}
