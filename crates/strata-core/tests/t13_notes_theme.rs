use strata_core::{
    extract_task_links, Background, Error, NewCollection, NewProject, NotePatch, Origin, Scope,
    SearchKind, Store, Theme, ThemeMode,
};

fn open(dir: &tempfile::TempDir) -> Store {
    Store::open(dir.path(), Origin::User).unwrap()
}

fn project(store: &mut Store) -> strata_core::Project {
    let c = store
        .create_collection(NewCollection {
            name: "Col".into(),
            symbol: "folder".into(),
            color: "#3B82F6".into(),
        })
        .unwrap();
    store
        .create_project(NewProject {
            collection_id: c.id,
            name: "Proyecto".into(),
            key: "PRJ".into(),
            symbol: "rocket".into(),
        })
        .unwrap()
}

fn theme(colors: &[&str]) -> Theme {
    Theme {
        mode: ThemeMode::Dark,
        colors: colors.iter().map(|c| c.to_string()).collect(),
        grain: 0.4,
        intensity: 0.7,
        background: Background::None,
    }
}

#[test]
fn note_crud_records_history() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let n = s.create_note(Scope::General, "Ideas").unwrap();
    assert_eq!(n.body_md, "");
    let u = s
        .update_note(
            n.id,
            NotePatch {
                body_md: Some("hola".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(u.body_md, "hola");
    assert!(u.updated_at >= n.updated_at);
    // No-op patch leaves updated_at alone.
    let same = s
        .update_note(
            n.id,
            NotePatch {
                body_md: Some("hola".into()),
                title: Some("Ideas".into()),
            },
        )
        .unwrap();
    assert_eq!(same.updated_at, u.updated_at);
    let second = s.create_note(Scope::General, "Otra").unwrap();
    let titles: Vec<_> = s
        .list_notes(Scope::General)
        .unwrap()
        .into_iter()
        .map(|n| n.title)
        .collect();
    assert_eq!(titles, ["Ideas", "Otra"]);
    assert!(second.sort > n.sort);
    assert!(s.create_note(Scope::General, "  ").is_err());

    s.delete_note(n.id).unwrap();
    let h = s.history(n.id).unwrap();
    assert!(h
        .iter()
        .all(|e| e.origin == Origin::User && e.table == "notes"));
    let whole: Vec<_> = h.iter().filter(|e| e.field == "*").collect();
    assert_eq!(whole.len(), 2);
    assert!(whole.iter().any(|e| e.old.is_none()));
    assert!(whole.iter().any(|e| e.new.is_none()));
    assert!(h.iter().any(|e| e.field == "body_md"));
    assert_eq!(s.list_notes(Scope::General).unwrap().len(), 1);
    assert_eq!(s.undo().unwrap().as_deref(), Some("note.delete"));
    let back = s.list_notes(Scope::General).unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!(back[0].body_md, "hola");
}

#[test]
fn notes_respect_archived_projects_and_scope() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let p = project(&mut s);
    let n = s.create_note(Scope::Project(p.id), "En proyecto").unwrap();
    assert!(s.list_notes(Scope::General).unwrap().is_empty());
    assert_eq!(s.list_notes(Scope::Project(p.id)).unwrap().len(), 1);
    s.archive_project(p.id).unwrap();
    assert!(matches!(
        s.create_note(Scope::Project(p.id), "x"),
        Err(Error::Archived)
    ));
    assert!(matches!(
        s.update_note(
            n.id,
            NotePatch {
                title: Some("y".into()),
                ..Default::default()
            }
        ),
        Err(Error::Archived)
    ));
    assert!(matches!(s.delete_note(n.id), Err(Error::Archived)));
}

#[test]
fn notes_are_searchable() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let n = s.create_note(Scope::General, "Reunión semanal").unwrap();
    s.update_note(
        n.id,
        NotePatch {
            body_md: Some("hablar de presupuesto".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let by_title = s.search("reunion", 10).unwrap();
    assert_eq!(by_title.len(), 1);
    assert_eq!(by_title[0].kind, SearchKind::Note);
    assert_eq!(by_title[0].id, n.id);
    assert_eq!(s.search("presup", 10).unwrap().len(), 1);
    s.delete_note(n.id).unwrap();
    assert!(s.search("presup", 10).unwrap().is_empty());
    s.undo().unwrap();
    assert_eq!(s.search("presup", 10).unwrap().len(), 1);
}

#[test]
fn extract_task_links_finds_ids() {
    assert_eq!(
        extract_task_links("ver [[CX-14]] y [[gen-2]]"),
        ["CX-14", "gen-2"]
    );
    assert_eq!(
        extract_task_links("[[AB-1]] [[AB-1]] [[ab-1]]"),
        ["AB-1", "ab-1"]
    );
    for none in [
        "[[A-1]]",
        "[[ABCDE-1]]",
        "[[AB-]]",
        "[AB-1]",
        "[[AB-1]",
        "[[AB 1]]",
    ] {
        assert!(extract_task_links(none).is_empty(), "{none}");
    }
    assert_eq!(extract_task_links("[[[AB-3]]]"), ["AB-3"]);
    assert_eq!(extract_task_links("ñ[[AB-3]]ñ"), ["AB-3"]);
}

#[test]
fn attachment_saved_inside_data_dir() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let rel = s.import_attachment(b"PNGDATA", "PNG").unwrap();
    assert!(
        rel.starts_with("attachments/") && rel.ends_with(".png"),
        "{rel}"
    );
    let path = s.attachment_path(&rel).unwrap();
    assert!(path.starts_with(dir.path()));
    assert_eq!(std::fs::read(&path).unwrap(), b"PNGDATA");
    let leftovers: Vec<_> = std::fs::read_dir(dir.path().join("attachments"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(leftovers.len(), 1);
    for ext in ["jpg", "jpeg", "gif", "webp", "heic"] {
        assert!(s.import_attachment(b"x", ext).is_ok(), "{ext}");
    }
}

#[test]
fn attachment_rejects_bad_extension_and_path_traversal() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    for ext in ["exe", "", "png/../x", "svg"] {
        assert!(matches!(
            s.import_attachment(b"x", ext),
            Err(Error::Validation(_))
        ));
    }
    for rel in [
        "../x",
        "attachments/../../x",
        "/etc/passwd",
        "other/x.png",
        "x.png",
        "attachments",
        "",
    ] {
        assert!(
            matches!(s.attachment_path(rel), Err(Error::Validation(_))),
            "{rel}"
        );
    }
}

#[test]
fn theme_validates_colors_and_ranges() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let p = project(&mut s);
    for scope in [Scope::General, Scope::Project(p.id)] {
        assert!(s.set_theme(scope, theme(&[])).is_err());
        assert!(s
            .set_theme(scope, theme(&["#111111", "#222222", "#333333", "#444444"]))
            .is_err());
        assert!(s.set_theme(scope, theme(&["red"])).is_err());
        let mut t = theme(&["#112233"]);
        t.grain = 1.5;
        assert!(s.set_theme(scope, t.clone()).is_err());
        t.grain = 0.5;
        t.intensity = -0.1;
        assert!(s.set_theme(scope, t.clone()).is_err());
        t.intensity = f32::NAN;
        assert!(s.set_theme(scope, t.clone()).is_err());
        t.intensity = 1.0;
        t.background = Background::Color("nope".into());
        assert!(s.set_theme(scope, t.clone()).is_err());
        t.background = Background::Image("attachments/missing.png".into());
        assert!(s.set_theme(scope, t.clone()).is_err());
        t.background = Background::Image("../x.png".into());
        assert!(s.set_theme(scope, t).is_err());
        assert!(s.set_theme(scope, theme(&["#112233", "#AABBCC"])).is_ok());
    }
}

#[test]
fn image_background_needs_existing_attachment() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let rel = s.import_attachment(b"img", "jpg").unwrap();
    let mut t = theme(&["#112233"]);
    t.background = Background::Image(rel);
    s.set_theme(Scope::General, t.clone()).unwrap();
    assert_eq!(s.theme(Scope::General).unwrap(), t);
}

#[test]
fn default_theme_when_unset() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let p = project(&mut s);
    let d = Theme {
        mode: ThemeMode::Auto,
        colors: vec!["field:232,0.55".into()],
        grain: 0.2,
        intensity: 0.5,
        background: Background::None,
    };
    assert_eq!(Theme::default(), d);
    assert_eq!(s.theme(Scope::General).unwrap(), d);
    assert_eq!(s.theme(Scope::Project(p.id)).unwrap(), d);
}

#[test]
fn project_theme_change_is_undoable_and_archived_guarded() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let p = project(&mut s);
    let t = theme(&["#112233"]);
    s.set_theme(Scope::Project(p.id), t.clone()).unwrap();
    assert_eq!(s.theme(Scope::Project(p.id)).unwrap(), t);
    assert_eq!(s.project(p.id).unwrap().theme, Some(t));
    assert!(s.undo().unwrap().is_some());
    assert_eq!(s.project(p.id).unwrap().theme, None);
    assert_eq!(s.theme(Scope::Project(p.id)).unwrap(), Theme::default());
    s.redo().unwrap();
    assert!(s.project(p.id).unwrap().theme.is_some());
    s.archive_project(p.id).unwrap();
    assert!(matches!(
        s.set_theme(Scope::Project(p.id), theme(&["#000000"])),
        Err(Error::Archived)
    ));
}

#[test]
fn general_theme_persists_in_setting_and_records_event() {
    let dir = tempfile::tempdir().unwrap();
    let t = theme(&["#ABCDEF"]);
    {
        let mut s = open(&dir);
        s.set_theme(Scope::General, t.clone()).unwrap();
        let stored: Option<Theme> = s.get_setting("theme.general").unwrap();
        assert_eq!(stored, Some(t.clone()));
    }
    let s = open(&dir);
    assert_eq!(s.theme(Scope::General).unwrap(), t);
}

#[test]
fn general_theme_change_is_undoable_and_redoable() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let first = theme(&["#111111"]);
    let second = theme(&["#222222"]);
    s.set_theme(Scope::General, first.clone()).unwrap();
    s.set_theme(Scope::General, second.clone()).unwrap();
    assert!(s.undo().unwrap().is_some());
    assert_eq!(s.theme(Scope::General).unwrap(), first);
    assert!(s.undo().unwrap().is_some());
    assert_eq!(s.theme(Scope::General).unwrap(), Theme::default());
    let stored: Option<Theme> = s.get_setting("theme.general").unwrap();
    assert_eq!(stored, None);
    s.redo().unwrap();
    assert_eq!(s.theme(Scope::General).unwrap(), first);
    s.redo().unwrap();
    assert_eq!(s.theme(Scope::General).unwrap(), second);
}

#[test]
fn undo_of_general_theme_conflicts_after_mcp_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut user = open(&dir);
    user.set_theme(Scope::General, theme(&["#111111"])).unwrap();
    let mut mcp = Store::open(dir.path(), Origin::Mcp).unwrap();
    let theirs = theme(&["#999999"]);
    mcp.set_theme(Scope::General, theirs.clone()).unwrap();
    assert!(matches!(user.undo(), Err(Error::UndoConflict)));
    assert_eq!(user.theme(Scope::General).unwrap(), theirs);
}

#[test]
fn note_by_id_and_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let n = s.create_note(Scope::General, "Nota").unwrap();
    assert_eq!(s.note(n.id).unwrap(), n);
    assert!(matches!(
        s.note(strata_core::Id::new()),
        Err(Error::NotFound { kind: "notes", .. })
    ));
}

#[test]
fn theme_accepts_field_colors() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let mut t = theme(&["field:220,0.3", "#3FA7D6", "field:0,1"]);
    t.background = Background::Color("field:10,0".into());
    s.set_theme(Scope::General, t.clone()).unwrap();
    assert_eq!(s.theme(Scope::General).unwrap(), t);
}

#[test]
fn theme_rejects_bad_field_colors() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    for bad in ["field:360,0.5", "field:-1,0.5", "field:20,1.5", "field:20", "field:a,b", "field:20,0.333"] {
        assert!(
            matches!(s.set_theme(Scope::General, theme(&[bad])), Err(Error::Validation(_))),
            "{bad}"
        );
    }
}

#[test]
fn default_theme_is_a_field_color() {
    let dir = tempfile::tempdir().unwrap();
    let s = open(&dir);
    assert_eq!(s.theme(Scope::General).unwrap().colors, vec!["field:232,0.55".to_string()]);
}

#[test]
fn collection_color_still_hex_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let r = s.create_collection(NewCollection {
        name: "Col".into(),
        symbol: "folder".into(),
        color: "field:20,0.5".into(),
    });
    assert!(matches!(r, Err(Error::Validation(_))));
}

#[test]
fn theme_accepts_exact_colors() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(&dir);
    let t = theme(&["exact:#3FA7D6", "field:220,0.3"]);
    s.set_theme(Scope::General, t.clone()).unwrap();
    assert_eq!(s.theme(Scope::General).unwrap(), t);
    for bad in ["exact:3FA7D6", "exact:#GG0000", "exact:", "exact:#3FA7D6 "] {
        assert!(s.set_theme(Scope::General, theme(&[bad])).is_err(), "{bad}");
    }
}
