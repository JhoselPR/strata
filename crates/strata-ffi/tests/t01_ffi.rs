use strata_ffi::*;

fn store() -> (tempfile::TempDir, std::sync::Arc<StrataStore>) {
    let dir = tempfile::tempdir().unwrap();
    let s = StrataStore::open(dir.path().to_string_lossy().into_owned(), None).unwrap();
    (dir, s)
}

#[test]
fn open_and_roundtrip_collection_and_project() {
    let (_d, s) = store();
    let c = s.create_collection("Trabajo".into(), "folder".into(), "#336699".into()).unwrap();
    assert_eq!(s.list_collections().unwrap().len(), 1);
    let c2 = s.update_collection(c.id.clone(), Some("Work".into()), None, None).unwrap();
    assert_eq!(c2.name, "Work");
    let p = s.create_project(c.id.clone(), "Web".into(), "WEB".into(), "globe".into()).unwrap();
    assert_eq!(p.key, "WEB");
    assert!(!p.archived);
    assert_eq!(s.project(p.id.clone()).unwrap().name, "Web");
    s.set_project_pinned(p.id.clone(), true).unwrap();
    assert!(s.list_projects(false).unwrap()[0].pinned);
    let p = s.update_project(p.id.clone(), Some("Sitio".into()), None).unwrap();
    assert_eq!(p.name, "Sitio");
    s.archive_project(p.id.clone()).unwrap();
    assert!(s.list_projects(false).unwrap().is_empty());
    assert_eq!(s.list_archived_projects().unwrap().len(), 1);
    assert!(!s.restore_project(p.id).unwrap().archived);
    s.set_ui_state("k".into(), "{}".into()).unwrap();
    assert_eq!(s.get_ui_state("k".into()).unwrap().as_deref(), Some("{}"));
    s.set_reminder_hour(7).unwrap();
    assert_eq!(s.reminder_hour().unwrap(), 7);
    s.set_default_reminder(ReminderRecord::DaysBefore { days: 2 }).unwrap();
    assert!(matches!(s.default_reminder().unwrap(), ReminderRecord::DaysBefore { days: 2 }));
    assert!(s.data_version().unwrap() >= 0);
    assert!(!s.data_dir().is_empty());
}

#[test]
fn ids_and_dates_are_strings() {
    let (_d, s) = store();
    assert!(matches!(s.project("not-an-id".into()), Err(StrataError::Validation { .. })));
    assert!(matches!(
        s.project_summary(None, "2026-13-01".into()),
        Err(StrataError::Validation { .. })
    ));
    let c = s.create_collection("A".into(), "folder".into(), "#336699".into()).unwrap();
    assert_eq!(c.id.len(), 36);
}

#[test]
fn errors_map_to_variants() {
    let (_d, s) = store();
    let c = s.create_collection("A".into(), "folder".into(), "#336699".into()).unwrap();
    s.create_project(c.id.clone(), "One".into(), "ONE".into(), "globe".into()).unwrap();
    assert!(matches!(
        s.create_project(c.id.clone(), "Two".into(), "ONE".into(), "globe".into()),
        Err(StrataError::DuplicateKey { .. })
    ));
    assert!(matches!(
        s.delete_collection(c.id.clone(), None),
        Err(StrataError::CollectionNotEmpty)
    ));
    assert!(matches!(
        s.project("00000000-0000-0000-0000-000000000001".into()),
        Err(StrataError::NotFound { .. })
    ));
}

#[test]
fn theme_roundtrip_with_image_background() {
    let (_d, s) = store();
    let rel = s.import_attachment(vec![1, 2, 3], "png".into()).unwrap();
    assert!(s.attachment_path(rel.clone()).unwrap().ends_with(".png"));
    let t = ThemeRecord {
        mode: ThemeModeRecord::Dark,
        colors: vec!["#112233".into(), "#445566".into()],
        grain: 0.5,
        intensity: 0.25,
        background: BackgroundRecord::Image { path: rel.clone() },
    };
    s.set_theme(None, t.clone()).unwrap();
    assert_eq!(s.theme(None).unwrap(), t);
    let c = s.create_collection("A".into(), "folder".into(), "#336699".into()).unwrap();
    let p = s.create_project(c.id, "One".into(), "ONE".into(), "globe".into()).unwrap();
    s.set_theme(Some(p.id.clone()), t.clone()).unwrap();
    assert_eq!(s.theme(Some(p.id)).unwrap(), t);
}

#[test]
fn summary_has_display_id() {
    let (_d, s) = store();
    let c = s.create_collection("A".into(), "folder".into(), "#336699".into()).unwrap();
    let p = s.create_project(c.id, "One".into(), "ONE".into(), "globe".into()).unwrap();
    let empty = s.project_summary(Some(p.id.clone()), "2026-12-09".into()).unwrap();
    assert!(empty.next_task.is_none());
    // Tasks are created through the MCP-style writer (the bridge has no task API yet).
    let mut core = strata_core::Store::open(
        std::path::Path::new(&s.data_dir()),
        strata_core::Origin::Mcp,
    )
    .unwrap();
    core.create_task(strata_core::NewTask {
        scope: strata_core::Scope::Project(p.id.parse().unwrap()),
        title: "Primera".into(),
        ..Default::default()
    })
    .unwrap();
    let sum = s.project_summary(Some(p.id), "2026-12-09".into()).unwrap();
    let n = sum.next_task.unwrap();
    assert_eq!(n.display_id, "ONE-1");
    assert_eq!(n.title, "Primera");
    assert_eq!((sum.open, sum.total), (1, 1));
}

#[test]
fn undo_labels_exposed() {
    let (_d, s) = store();
    assert_eq!(s.undo_label().unwrap(), None);
    s.create_collection("A".into(), "folder".into(), "#336699".into()).unwrap();
    assert_eq!(s.undo_label().unwrap().as_deref(), Some("collection.create"));
    assert_eq!(s.undo().unwrap().as_deref(), Some("collection.create"));
    assert_eq!(s.redo_label().unwrap().as_deref(), Some("collection.create"));
    assert!(s.list_collections().unwrap().is_empty());
    let a = StrataStore::open_as_agent(s.data_dir()).unwrap();
    a.create_collection("B".into(), "folder".into(), "#336699".into()).unwrap();
    assert_eq!(s.undo_label().unwrap(), None);
}

#[test]
fn validation_has_code_and_english() {
    let (_d, s) = store();
    let mut t = s.theme(None).unwrap();
    t.colors.clear();
    match s.set_theme(None, t) {
        Err(StrataError::Validation { code, args, message }) => {
            assert_eq!(code, "theme.colors_count");
            assert!(args.is_empty());
            assert_eq!(message, "theme needs 1 to 3 colors");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn rule_violation_is_structured() {
    use strata_core::{Error, RequiredField, Violation};
    let e = StrataError::from(Error::RuleViolation(vec![
        Violation::WipLimit { limit: 1 },
        Violation::MissingField(RequiredField::DueDate),
        Violation::OnlyFrom { allowed: vec!["Doing".into()] },
        Violation::PendingDependencies(2),
    ]));
    match e {
        StrataError::RuleViolation { violations } => assert_eq!(
            violations,
            vec![
                ViolationRecord::WipLimit { limit: 1 },
                ViolationRecord::MissingField { field: "due_date".into() },
                ViolationRecord::OnlyFrom { allowed: vec!["Doing".into()] },
                ViolationRecord::PendingDependencies { count: 2 },
            ]
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn open_with_locale_es() {
    let dir = tempfile::tempdir().unwrap();
    let s = StrataStore::open(dir.path().to_string_lossy().into_owned(), Some("es".into())).unwrap();
    assert_eq!(s.locale().unwrap(), "es");
    drop(s);
    let bad = StrataStore::open(dir.path().to_string_lossy().into_owned(), Some("fr".into()));
    assert!(matches!(bad, Err(StrataError::Validation { code, .. }) if code == "locale.invalid"));
}

#[test]
fn code_lists_are_exported() {
    assert!(invalid_codes().contains(&"theme.colors_count".to_string()));
    assert!(undo_codes().contains(&"collection.create".to_string()));
}

fn core_store(s: &StrataStore) -> strata_core::Store {
    strata_core::Store::open(std::path::Path::new(&s.data_dir()), strata_core::Origin::Mcp).unwrap()
}

fn general(core: &mut strata_core::Store, title: &str) -> strata_core::Task {
    core.create_task(strata_core::NewTask { title: title.into(), ..Default::default() }).unwrap()
}

#[test]
fn has_dependents_names_the_tasks() {
    let (_d, s) = store();
    let mut core = core_store(&s);
    let a = general(&mut core, "A");
    let b = general(&mut core, "B");
    core.add_dependency(b.id, strata_core::NewDependency::Task { task_id: a.id }).unwrap();
    let err = core.archive_task(a.id, false).unwrap_err();
    let want = format!("{} B", core.display_id(&core.task(b.id).unwrap()).unwrap());
    match error_from_core(&core, err) {
        StrataError::HasDependents { tasks } => assert_eq!(tasks, vec![want]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn dependency_cycle_is_its_own_error() {
    let (_d, s) = store();
    let mut core = core_store(&s);
    let a = general(&mut core, "A");
    let b = general(&mut core, "B");
    core.add_dependency(b.id, strata_core::NewDependency::Task { task_id: a.id }).unwrap();
    let err = core
        .add_dependency(a.id, strata_core::NewDependency::Task { task_id: b.id })
        .unwrap_err();
    assert!(matches!(error_from_core(&core, err), StrataError::DependencyCycle));
}

#[test]
fn phase_record_exposes_block_pending_deps() {
    let (_d, s) = store();
    let mut core = core_store(&s);
    let phases = s.phases(None).unwrap();
    assert!(phases.iter().all(|p| !p.block_pending_deps));
    let id = phases.iter().find(|p| p.done).unwrap().id.parse().unwrap();
    let rules = strata_core::PhaseRules { block_pending_deps: true, ..Default::default() };
    core.set_phase_rules(id, rules).unwrap();
    let after = s.phases(None).unwrap();
    let done = after.iter().find(|p| p.done).unwrap();
    assert!(done.block_pending_deps);
    assert_eq!(after.iter().filter(|p| p.block_pending_deps).count(), 1);
}
