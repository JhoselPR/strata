use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use kanstra_core::{
    Background, Error, ExportScope, NewCollection, NewDependency, NewProject, NewTask, NotePatch,
    Origin, PhaseRules, Project, Scope, Store, Task, TaskPatch, TaskQuery, Theme, ThemeMode,
};
use serde_json::{json, Value};

fn open(dir: &Path) -> Store {
    Store::open(dir, Origin::User).unwrap()
}

fn collection(s: &mut Store, name: &str) -> kanstra_core::Collection {
    s.create_collection(NewCollection {
        name: name.into(),
        symbol: "folder".into(),
        color: "#3B82F6".into(),
    })
    .unwrap()
}

fn project(s: &mut Store, collection_id: kanstra_core::Id, name: &str, key: &str) -> Project {
    s.create_project(NewProject {
        collection_id,
        name: name.into(),
        key: key.into(),
        symbol: "rocket".into(),
    })
    .unwrap()
}

fn task(s: &mut Store, scope: Scope, title: &str) -> Task {
    s.create_task(NewTask {
        scope,
        title: title.into(),
        ..Default::default()
    })
    .unwrap()
}

fn describe(s: &mut Store, t: &Task, md: &str) -> Task {
    s.update_task(
        t.id,
        TaskPatch {
            description_md: Some(md.into()),
            ..Default::default()
        },
    )
    .unwrap()
}

fn note(s: &mut Store, scope: Scope, title: &str, body: &str) {
    let n = s.create_note(scope, title).unwrap();
    s.update_note(
        n.id,
        NotePatch {
            body_md: Some(body.into()),
            ..Default::default()
        },
    )
    .unwrap();
}

fn all_tasks(s: &Store) -> Vec<Task> {
    s.list_tasks(&TaskQuery {
        include_archived: true,
        ..Default::default()
    })
    .unwrap()
}

fn titles(s: &Store) -> Vec<String> {
    let mut t: Vec<String> = all_tasks(s).into_iter().map(|t| t.title).collect();
    t.sort();
    t
}

fn by_key(s: &Store, key: &str) -> Project {
    s.list_projects(true)
        .unwrap()
        .into_iter()
        .find(|p| p.key == key)
        .unwrap_or_else(|| panic!("no project {key}"))
}

fn phase_names(s: &Store, scope: Scope) -> Vec<String> {
    s.phases(scope)
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect()
}

fn theme(background: Background) -> Theme {
    Theme {
        mode: ThemeMode::Dark,
        colors: vec!["#112233".into()],
        grain: 0.5,
        intensity: 0.25,
        background,
    }
}

/// Everything a "nothing was written" check compares.
fn snapshot(s: &Store) -> Value {
    let notes: usize = s.list_notes(Scope::General).unwrap().len()
        + s.list_projects(true)
            .unwrap()
            .iter()
            .map(|p| s.list_notes(Scope::Project(p.id)).unwrap().len())
            .sum::<usize>();
    json!({
        "collections": s.list_collections().unwrap().len(),
        "projects": s.list_projects(true).unwrap().len(),
        "people": s.list_people().unwrap().len(),
        "tasks": titles(s),
        "general_labels": s.list_labels(Scope::General).unwrap().len(),
        "notes": notes,
        "theme": format!("{:?}", s.theme(Scope::General).unwrap()),
    })
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn write_json(dir: &Path, v: &Value) -> PathBuf {
    let path = dir.join("doc.json");
    fs::write(&path, serde_json::to_string(v).unwrap()).unwrap();
    path
}

fn today() -> String {
    chrono::Local::now()
        .date_naive()
        .format("%Y-%m-%d")
        .to_string()
}

/// A store with a bit of everything; returns it with the key of its main project.
fn rich_store(dir: &Path) -> Store {
    let mut s = open(dir);
    let c = collection(&mut s, "Trabajo");
    let cx = project(&mut s, c.id, "Cortex", "CX");
    let old = project(&mut s, c.id, "Viejo", "OLD");
    let ana = s.create_person("Ana", "#FF0000").unwrap();
    let bug = s
        .create_label(Scope::Project(cx.id), "bug", "#00FF00")
        .unwrap();
    s.create_label(Scope::General, "Casa", "#0000FF").unwrap();

    let phases = s.phases(Scope::Project(cx.id)).unwrap();
    s.set_phase_rules(
        phases[2].id,
        PhaseRules {
            only_from: vec![phases[1].id],
            ..Default::default()
        },
    )
    .unwrap();

    let t1 = s
        .create_task(NewTask {
            scope: Scope::Project(cx.id),
            title: "Diseñar".into(),
            label_ids: vec![bug.id],
            assignee_id: Some(ana.id),
            ..Default::default()
        })
        .unwrap();
    let t2 = task(&mut s, Scope::Project(cx.id), "Construir");
    describe(&mut s, &t2, "después de [[CX-1]]");
    s.add_checklist_item(t1.id, "boceto").unwrap();
    s.add_dependency(t2.id, NewDependency::Task { task_id: t1.id })
        .unwrap();
    s.add_dependency(
        t2.id,
        NewDependency::Person {
            person_id: ana.id,
            note: "revisar".into(),
        },
    )
    .unwrap();
    s.add_dependency(
        t1.id,
        NewDependency::External {
            text: "proveedor".into(),
        },
    )
    .unwrap();
    let t3 = task(&mut s, Scope::Project(cx.id), "Descartada");
    s.archive_task(t3.id, false).unwrap();
    note(&mut s, Scope::Project(cx.id), "Plan", "ver [[CX-2]]");

    task(&mut s, Scope::Project(old.id), "Antigua");
    s.archive_project(old.id).unwrap();

    task(&mut s, Scope::General, "Comprar pan");
    note(&mut s, Scope::General, "Ideas", "[[GEN-1]]");
    s.set_theme(Scope::General, theme(Background::Color("#445566".into())))
        .unwrap();
    s
}

#[test]
fn roundtrip_all_into_empty_store() {
    let (a, b, out) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let src = rich_store(a.path());
    let path = src.export(ExportScope::All, out.path(), false).unwrap();
    assert_eq!(
        path.file_name().unwrap().to_string_lossy(),
        format!("kanstra-export-{}.json", today())
    );
    let doc = read_json(&path);
    assert_eq!(doc["format"], "kanstra");
    assert_eq!(doc["version"], 1);
    assert!(doc["exported_at"].is_string());
    for key in [
        "collections",
        "projects",
        "phases",
        "labels",
        "people",
        "tasks",
        "checklist_items",
        "dependencies",
        "notes",
    ] {
        assert!(doc[key].is_array(), "{key}");
    }
    assert!(doc["general"]["theme"].is_object());
    assert!(doc.get("events").is_none() && doc.get("history").is_none());

    let mut dst = open(b.path());
    let report = dst.import(&path).unwrap();
    assert_eq!(report.projects, 2);
    assert_eq!(report.tasks, 5);
    assert_eq!(report.notes, 2);

    assert_eq!(snapshot(&dst), snapshot(&src));
    assert_eq!(titles(&dst), titles(&src));
    let cx = by_key(&dst, "CX");
    let src_cx = by_key(&src, "CX");
    assert_ne!(cx.id, src_cx.id, "ids are reassigned");
    assert_eq!(
        phase_names(&dst, Scope::Project(cx.id)),
        phase_names(&src, Scope::Project(src_cx.id))
    );
    assert_eq!(cx.next_number, src_cx.next_number);
    // Archived flags survive.
    assert!(by_key(&dst, "OLD").archived_at.is_some());
    let archived = dst.task_by_display_id("CX-3").unwrap();
    assert!(archived.archived_at.is_some());

    // Dependency structure, labels, assignee, checklist.
    let t1 = dst.task_by_display_id("CX-1").unwrap();
    let t2 = dst.task_by_display_id("CX-2").unwrap();
    let labels: Vec<String> = dst
        .dependencies(t2.id)
        .unwrap()
        .into_iter()
        .map(|d| d.label)
        .collect();
    assert_eq!(labels, vec!["CX-1 Diseñar".to_string(), "Ana".to_string()]);
    assert_eq!(dst.dependencies(t1.id).unwrap()[0].label, "proveedor");
    let ana = dst.list_people().unwrap()[0].clone();
    assert_eq!(t1.assignee_id, Some(ana.id));
    let bug = &dst.list_labels(Scope::Project(cx.id)).unwrap()[0];
    assert_eq!(t1.label_ids, vec![bug.id]);
    assert_eq!(dst.checklist(t1.id).unwrap()[0].text, "boceto");
    assert_eq!(t2.description_md, "después de [[CX-1]]");
    assert_eq!(
        dst.theme(Scope::General).unwrap(),
        src.theme(Scope::General).unwrap()
    );

    // One write: a single undo removes everything the import added.
    assert_eq!(dst.undo().unwrap().as_deref(), Some("Importar"));
    assert!(dst.list_projects(true).unwrap().is_empty());
    assert!(all_tasks(&dst).is_empty());
    assert!(dst.list_collections().unwrap().is_empty());
    assert_eq!(dst.theme(Scope::General).unwrap(), Theme::default());
}

#[test]
fn project_only_export_includes_collection_and_people() {
    let (a, b, out) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let mut src = rich_store(a.path());
    collection(&mut src, "Otra");
    src.create_person("Nadie", "#123456").unwrap();
    let luis = src.create_person("Luis", "#654321").unwrap();
    let cx = by_key(&src, "CX");
    let t = task(&mut src, Scope::Project(cx.id), "Pedir");
    src.add_dependency(
        t.id,
        NewDependency::Person {
            person_id: luis.id,
            note: String::new(),
        },
    )
    .unwrap();

    let path = src
        .export(ExportScope::Project(cx.id), out.path(), false)
        .unwrap();
    let doc = read_json(&path);
    let names = |key: &str, field: &str| -> Vec<String> {
        let mut v: Vec<String> = doc[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x[field].as_str().unwrap().to_owned())
            .collect();
        v.sort();
        v
    };
    assert_eq!(names("collections", "name"), vec!["Trabajo"]);
    assert_eq!(names("projects", "key"), vec!["CX"]);
    assert_eq!(names("people", "name"), vec!["Ana", "Luis"]);
    assert_eq!(names("notes", "title"), vec!["Plan"]);
    assert_eq!(names("labels", "name"), vec!["bug"]);
    assert_eq!(doc["tasks"].as_array().unwrap().len(), 4);
    assert_eq!(doc["phases"].as_array().unwrap().len(), 3);
    assert!(doc["general"]["theme"].is_null());

    let mut dst = open(b.path());
    let report = dst.import(&path).unwrap();
    assert_eq!((report.projects, report.tasks, report.notes), (1, 4, 1));
    assert_eq!(by_key(&dst, "CX").name, "Cortex");
}

#[test]
fn key_collision_renamed() {
    let (a, b, out) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let src = rich_store(a.path());
    let path = src.export(ExportScope::All, out.path(), false).unwrap();

    let mut dst = open(b.path());
    // Same collection name in another case/accents: reused, not duplicated.
    let c = collection(&mut dst, " trabajo ");
    let own = project(&mut dst, c.id, "Mío", "CX");
    dst.create_person("ANA", "#000000").unwrap();
    dst.import(&path).unwrap();

    assert_eq!(dst.list_collections().unwrap().len(), 1);
    assert_eq!(dst.list_people().unwrap().len(), 1);
    assert_eq!(by_key(&dst, "CX").id, own.id);
    let cxa = by_key(&dst, "CXA");
    assert_eq!(cxa.name, "Cortex");
    assert_eq!(cxa.collection_id, c.id);
    // Imported tasks keep their numbers under the new key...
    let t2 = dst.task_by_display_id("CXA-2").unwrap();
    assert_eq!(t2.title, "Construir");
    // ...and links to them are rewritten (ruling 4), case-insensitively on the key.
    assert_eq!(t2.description_md, "después de [[CXA-1]]");
    let notes = dst.list_notes(Scope::Project(cxa.id)).unwrap();
    assert_eq!(notes[0].body_md, "ver [[CXA-2]]");
    let deps = dst.dependencies(t2.id).unwrap();
    assert_eq!(deps[0].label, "CXA-1 Diseñar");
    assert_eq!(
        dst.dependencies(t2.id).unwrap()[1].dep.person_id,
        Some(dst.list_people().unwrap()[0].id)
    );
}

#[test]
fn key_collision_tries_letters_up_to_four_chars() {
    let (a, b, out) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let mut src = open(a.path());
    let c = collection(&mut src, "C");
    let p = project(&mut src, c.id, "P", "CX");
    let t = task(&mut src, Scope::Project(p.id), "x");
    describe(&mut src, &t, "[[cx-1]] y [[CX-9]] y [[CXZ-1]]");
    let path = src.export(ExportScope::All, out.path(), false).unwrap();

    let mut dst = open(b.path());
    let c2 = collection(&mut dst, "Otra");
    project(&mut dst, c2.id, "a", "CX");
    for l in 'A'..='Z' {
        project(&mut dst, c2.id, "b", &format!("CX{l}"));
    }
    dst.import(&path).unwrap();
    let imported = by_key(&dst, "CXAA");
    assert_eq!(imported.name, "P");
    let t = dst.task_by_display_id("CXAA-1").unwrap();
    // Every link to a renamed imported key changes, even to numbers not in the
    // file (e.g. a deleted task); other keys are left alone.
    assert_eq!(t.description_md, "[[CXAA-1]] y [[CXAA-9]] y [[CXZ-1]]");

    // A four-letter key has no room for letters: Validation, nothing written.
    let (a2, out2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut src = open(a2.path());
    let c = collection(&mut src, "C");
    project(&mut src, c.id, "P", "ABCD");
    let path = src.export(ExportScope::All, out2.path(), false).unwrap();
    project(&mut dst, c2.id, "abcd", "ABCD");
    let before = snapshot(&dst);
    assert!(matches!(dst.import(&path), Err(Error::Validation(_))));
    assert_eq!(snapshot(&dst), before);
}

#[test]
fn import_rejects_newer_version_and_writes_nothing() {
    let (a, b, out) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let src = rich_store(a.path());
    let path = src.export(ExportScope::All, out.path(), false).unwrap();
    let doc = read_json(&path);

    let mut dst = open(b.path());
    collection(&mut dst, "Existente");
    let before = snapshot(&dst);

    let mut newer = doc.clone();
    newer["version"] = json!(2);
    let p = write_json(out.path(), &newer);
    assert!(matches!(dst.import(&p), Err(Error::UnsupportedFormat(2))));
    assert_eq!(snapshot(&dst), before);

    let mut other = doc.clone();
    other["format"] = json!("trello");
    let p = write_json(out.path(), &other);
    assert!(matches!(dst.import(&p), Err(Error::Validation(_))));
    assert_eq!(snapshot(&dst), before);

    // A dangling reference is caught before anything is written.
    let mut broken = doc.clone();
    broken["tasks"][0]["phase_id"] = json!(kanstra_core::Id::new());
    let p = write_json(out.path(), &broken);
    assert!(matches!(dst.import(&p), Err(Error::Validation(_))));
    assert_eq!(snapshot(&dst), before);

    // Dates out of 1900..=2200 are rejected like any invalid value.
    for (field, date) in [("due_date", "2300-01-01"), ("start_date", "1899-12-31")] {
        let mut bad = doc.clone();
        bad["tasks"][0][field] = json!(date);
        bad["tasks"][0]["due_date"] = json!(if field == "due_date" {
            date
        } else {
            "2030-01-01"
        });
        let p = write_json(out.path(), &bad);
        assert!(
            matches!(dst.import(&p), Err(Error::Validation(_))),
            "{field} {date}"
        );
        assert_eq!(snapshot(&dst), before);
    }

    // A task number at the end of u32 leaves no next number for the project.
    let mut last = doc.clone();
    let i = last["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .position(|t| t["scope"] != json!("general"))
        .unwrap();
    last["tasks"][i]["number"] = json!(u32::MAX);
    let p = write_json(out.path(), &last);
    assert!(matches!(dst.import(&p), Err(Error::Validation(_))));
    assert_eq!(snapshot(&dst), before);

    // The last undoable action is still the user's own.
    assert_eq!(dst.undo().unwrap().as_deref(), Some("Crear colección"));
}

#[test]
fn import_with_exhausted_general_counter_writes_nothing() {
    let (a, b, out) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let mut src = open(a.path());
    task(&mut src, Scope::General, "general");
    let path = src.export(ExportScope::All, out.path(), false).unwrap();
    let mut dst = open(b.path());
    collection(&mut dst, "Existente");
    rusqlite::Connection::open(b.path().join("kanstra.db"))
        .unwrap()
        .execute(
            "UPDATE settings SET value = '4294967295' WHERE key = 'general_next_number'",
            [],
        )
        .unwrap();
    let before = snapshot(&dst);
    assert!(matches!(dst.import(&path), Err(Error::Validation(_))));
    assert_eq!(snapshot(&dst), before);
}

#[test]
fn malformed_json_writes_nothing() {
    let (b, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut dst = open(b.path());
    collection(&mut dst, "Existente");
    let before = snapshot(&dst);
    for text in [
        "{not json",
        "[]",
        r#"{"format":"kanstra","version":1}"#,
        r#"{"format":"kanstra","version":1,"exported_at":"x","collections":[{"id":"nope"}],
            "projects":[],"phases":[],"labels":[],"people":[],"tasks":[],
            "checklist_items":[],"dependencies":[],"notes":[],"general":{"theme":null}}"#,
    ] {
        let p = out.path().join("bad.json");
        fs::write(&p, text).unwrap();
        let err = dst.import(&p);
        assert!(
            matches!(err, Err(Error::Validation(_) | Error::Json(_))),
            "{text}: {err:?}"
        );
        assert_eq!(snapshot(&dst), before);
    }
    assert_eq!(dst.undo().unwrap().as_deref(), Some("Crear colección"));
}

#[test]
fn zip_export_contains_attachments_and_imports_them() {
    let (a, b, out) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let mut src = rich_store(a.path());
    let rel = src.import_attachment(b"PNGDATA", "png").unwrap();
    let cx = by_key(&src, "CX");
    note(
        &mut src,
        Scope::Project(cx.id),
        "Foto",
        &format!("![x]({rel})"),
    );
    src.set_theme(Scope::Project(cx.id), theme(Background::Image(rel.clone())))
        .unwrap();

    let path = src.export(ExportScope::All, out.path(), true).unwrap();
    assert_eq!(
        path.file_name().unwrap().to_string_lossy(),
        format!("kanstra-export-{}.zip", today())
    );
    let mut zip = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
    let mut names: Vec<String> = (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().unwrap().into_owned())
        .filter(|n| !n.ends_with('/'))
        .collect();
    names.sort();
    assert_eq!(names, vec![rel.clone(), "export.json".to_string()]);
    let mut json = String::new();
    zip.by_name("export.json")
        .unwrap()
        .read_to_string(&mut json)
        .unwrap();
    let doc: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(doc["format"], "kanstra");

    let mut dst = open(b.path());
    let report = dst.import(&path).unwrap();
    assert_eq!(report.notes, 3);
    assert_eq!(fs::read(b.path().join(&rel)).unwrap(), b"PNGDATA");
    let cx = by_key(&dst, "CX");
    assert_eq!(
        dst.theme(Scope::Project(cx.id)).unwrap().background,
        Background::Image(rel.clone())
    );

    // Importing again: the file already exists and is not copied over.
    fs::write(b.path().join(&rel), b"LOCAL").unwrap();
    dst.import(&path).unwrap();
    assert_eq!(fs::read(b.path().join(&rel)).unwrap(), b"LOCAL");
    assert_eq!(by_key(&dst, "CXA").name, "Cortex");
}

#[test]
fn export_names_do_not_overwrite_same_day_exports() {
    let (a, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let src = rich_store(a.path());
    let first = src.export(ExportScope::All, out.path(), false).unwrap();
    let second = src.export(ExportScope::All, out.path(), false).unwrap();
    let third = src.export(ExportScope::All, out.path(), false).unwrap();
    let d = today();
    assert_eq!(
        files_in(out.path()),
        vec![
            format!("kanstra-export-{d}-2.json"),
            format!("kanstra-export-{d}-3.json"),
            format!("kanstra-export-{d}.json"),
        ]
    );
    assert_eq!(read_json(&first)["tasks"], read_json(&second)["tasks"]);
    assert_eq!(
        third.file_name().unwrap().to_string_lossy(),
        format!("kanstra-export-{d}-3.json")
    );
}

#[test]
fn only_from_and_dependencies_are_remapped() {
    let (a, b, out) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let src = rich_store(a.path());
    let path = src.export(ExportScope::All, out.path(), false).unwrap();
    let mut dst = open(b.path());
    dst.import(&path).unwrap();
    // Second import of the same file: everything must point inside its own copy.
    dst.import(&path).unwrap();
    for key in ["CX", "CXA"] {
        let p = by_key(&dst, key);
        let phases = dst.phases(Scope::Project(p.id)).unwrap();
        assert_eq!(phases[2].rules.only_from, vec![phases[1].id], "{key}");
        let t1 = dst.task_by_display_id(&format!("{key}-1")).unwrap();
        let t2 = dst.task_by_display_id(&format!("{key}-2")).unwrap();
        let deps = dst.dependencies(t2.id).unwrap();
        assert_eq!(deps[0].dep.target_task_id, Some(t1.id), "{key}");
        assert_eq!(deps[0].dep.task_id, t2.id);
        assert!(phases.iter().any(|ph| ph.id == t1.phase_id));
    }
    // People reused by name on the second import.
    assert_eq!(dst.list_people().unwrap().len(), 1);
}

#[test]
fn general_tasks_get_new_numbers_and_match_labels_and_phases_by_name() {
    let (a, b, out) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let mut src = open(a.path());
    let casa = src.create_label(Scope::General, "Casa", "#0000FF").unwrap();
    let nueva = src
        .create_label(Scope::General, "Nueva", "#00FFFF")
        .unwrap();
    let curso = src.phases(Scope::General).unwrap()[1].clone();
    let g1 = src
        .create_task(NewTask {
            title: "Pan".into(),
            phase_id: Some(curso.id),
            label_ids: vec![casa.id, nueva.id],
            ..Default::default()
        })
        .unwrap();
    let raro = src.create_phase(Scope::General, "Rara", "#111111").unwrap();
    src.create_task(NewTask {
        title: "Leche".into(),
        phase_id: Some(raro.id),
        ..Default::default()
    })
    .unwrap();
    describe(&mut src, &g1, "ver [[gen-2]]");
    note(
        &mut src,
        Scope::General,
        "N",
        "[[GEN-1]] [[GEN-2]] [[GEN-40]]",
    );
    let path = src.export(ExportScope::All, out.path(), false).unwrap();

    let mut dst = open(b.path());
    let own_casa = dst
        .create_label(Scope::General, " CASA ", "#FFFFFF")
        .unwrap();
    task(&mut dst, Scope::General, "Mía");
    let report = dst.import(&path).unwrap();
    assert_eq!(report.tasks, 2);

    let pan = dst.task_by_display_id("GEN-2").unwrap();
    let leche = dst.task_by_display_id("GEN-3").unwrap();
    assert_eq!((pan.title.as_str(), leche.title.as_str()), ("Pan", "Leche"));
    let phases = dst.phases(Scope::General).unwrap();
    assert_eq!(phases.len(), 3, "General phases are not imported");
    assert_eq!(pan.phase_id, phases[1].id, "matched by name");
    assert_eq!(leche.phase_id, phases[0].id, "unknown name: first phase");
    let labels = dst.list_labels(Scope::General).unwrap();
    assert_eq!(labels.len(), 2);
    let created = labels.iter().find(|l| l.name == "Nueva").unwrap();
    assert_eq!(pan.label_ids, vec![own_casa.id, created.id]);
    assert_eq!(pan.description_md, "ver [[GEN-3]]");
    let notes = dst.list_notes(Scope::General).unwrap();
    // GEN is renumbered per task: a number not in the file stays as it is.
    assert_eq!(notes[0].body_md, "[[GEN-2]] [[GEN-3]] [[GEN-40]]");
    assert_eq!(task(&mut dst, Scope::General, "Siguiente").number, 4);
}

#[test]
fn general_theme_only_when_unset_and_missing_images_dropped() {
    let (a, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut src = rich_store(a.path());
    let rel = src.import_attachment(b"IMG", "jpg").unwrap();
    let cx = by_key(&src, "CX");
    src.set_theme(Scope::Project(cx.id), theme(Background::Image(rel.clone())))
        .unwrap();
    src.set_theme(Scope::General, theme(Background::Image(rel.clone())))
        .unwrap();
    // Plain JSON: no attachments travel with it.
    let path = src.export(ExportScope::All, out.path(), false).unwrap();

    let b = tempfile::tempdir().unwrap();
    let mut dst = open(b.path());
    dst.import(&path).unwrap();
    let general = dst.theme(Scope::General).unwrap();
    assert_eq!(general.background, Background::None);
    assert_eq!(general.colors, vec!["#112233".to_string()]);
    let cx = by_key(&dst, "CX");
    assert_eq!(
        dst.theme(Scope::Project(cx.id)).unwrap().background,
        Background::None
    );

    let c = tempfile::tempdir().unwrap();
    let mut dst = open(c.path());
    let mine = theme(Background::Color("#ABCDEF".into()));
    dst.set_theme(Scope::General, mine.clone()).unwrap();
    dst.import(&path).unwrap();
    assert_eq!(dst.theme(Scope::General).unwrap(), mine);
}

fn zip_with(path: &Path, entries: &[(&str, &[u8])]) {
    let mut w = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (name, bytes) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(bytes).unwrap();
    }
    w.finish().unwrap();
}

#[test]
fn zip_with_path_traversal_is_rejected_and_writes_nothing() {
    let (a, b, out) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let src = rich_store(a.path());
    let json = fs::read(src.export(ExportScope::All, out.path(), false).unwrap()).unwrap();

    let mut dst = open(b.path());
    collection(&mut dst, "Existente");
    let before = snapshot(&dst);
    let attachments_before = files_in(&b.path().join("attachments"));
    for bad in [
        "../evil.png",
        "attachments/../../evil.png",
        "/tmp/evil.png",
        "attachments/sub/evil.png",
        "other/evil.png",
        "attachments\\..\\evil.png",
    ] {
        let z = out.path().join("bad.zip");
        zip_with(&z, &[("export.json", &json), (bad, b"EVIL")]);
        let err = dst.import(&z);
        assert!(matches!(err, Err(Error::Validation(_))), "{bad}: {err:?}");
        assert_eq!(snapshot(&dst), before, "{bad}");
        assert_eq!(files_in(&b.path().join("attachments")), attachments_before);
        assert!(!b.path().join("evil.png").exists());
        assert!(!out.path().join("evil.png").exists());
    }
    // A zip without export.json is refused too.
    let z = out.path().join("empty.zip");
    zip_with(&z, &[("attachments/x.png", b"X")]);
    assert!(matches!(dst.import(&z), Err(Error::Validation(_))));
    assert_eq!(files_in(&b.path().join("attachments")), attachments_before);
    assert_eq!(dst.undo().unwrap().as_deref(), Some("Crear colección"));
}
