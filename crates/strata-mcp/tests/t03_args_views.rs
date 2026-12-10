mod common;
use common::seed;
use strata_core::{Error, Origin, PhaseRules, RequiredField, Scope, Store, Violation};
use strata_mcp::tools::args::*;
use strata_mcp::tools::errors::{from_core, from_core_in};
use strata_mcp::tools::view::*;
use strata_mcp::tools::ToolError;
use serde_json::json;

fn setup() -> (tempfile::TempDir, common::Seed, Store) {
    let dir = tempfile::tempdir().unwrap();
    let s = seed(dir.path());
    let store = Store::open(dir.path(), Origin::Mcp).unwrap();
    (dir, s, store)
}

fn invalid(e: ToolError) -> String {
    match e {
        ToolError::InvalidArgs(m) => m,
        e => panic!("expected InvalidArgs, got {e:?}"),
    }
}
fn failed(e: ToolError) -> String {
    match e {
        ToolError::Failed(m) => m,
        e => panic!("expected Failed, got {e:?}"),
    }
}

#[test]
fn bad_identifiers_give_clear_errors() {
    let (_d, _s, store) = setup();
    assert_eq!(
        invalid(resolve_task(&store, "task", "CX14").unwrap_err()),
        "argument task: expected a task id like CX-14 or a UUID (got 'CX14')"
    );
    assert_eq!(
        invalid(resolve_task(&store, "before", " x ").unwrap_err()),
        "argument before: expected a task id like CX-14 or a UUID (got 'x')"
    );
    let m = failed(resolve_scope(&store, "ZZ").unwrap_err());
    assert!(m.contains("ZZ") && m.contains("\"general\""), "{m}");
    assert_eq!(
        invalid(uuid_arg(&json!({"note": "x"}), "note").unwrap_err()),
        "argument note must be a UUID (got 'x')"
    );
    assert_eq!(
        failed(resolve_task(&store, "task", "ZZ-1").unwrap_err()),
        "task not found: ZZ-1"
    );
    assert_eq!(
        failed(resolve_task(&store, "task", "CX-99").unwrap_err()),
        "task not found: CX-99"
    );
    assert_eq!(
        failed(resolve_project(&store, "general").unwrap_err()),
        "project not found: general"
    );
    let u = "0192f3a0-0000-7000-8000-000000000000";
    assert_eq!(
        failed(resolve_task(&store, "task", u).unwrap_err()),
        format!("task not found: {u}")
    );
    assert_eq!(
        failed(resolve_project(&store, u).unwrap_err()),
        format!("project not found: {u}")
    );
}

#[test]
fn display_id_case_insensitive() {
    let (_d, s, store) = setup();
    assert_eq!(resolve_task(&store, "task", "cx-2").unwrap().id, s.cx2.id);
    assert_eq!(resolve_task(&store, "task", "gen-1").unwrap().id, s.gen1.id);
    assert_eq!(
        resolve_task(&store, "task", &s.cx1.id.to_string())
            .unwrap()
            .id,
        s.cx1.id
    );
    assert_eq!(resolve_project(&store, "cx").unwrap().id, s.project);
    assert_eq!(
        resolve_project(&store, &s.project.to_string()).unwrap().key,
        "CX"
    );
    assert_eq!(resolve_scope(&store, "General").unwrap(), Scope::General);
    assert_eq!(resolve_scope(&store, "GEN").unwrap(), Scope::General);
    assert_eq!(resolve_scope(&store, " gen ").unwrap(), Scope::General);
    assert_eq!(
        resolve_scope(&store, "cx").unwrap(),
        Scope::Project(s.project)
    );
}

#[test]
fn archived_projects_resolve() {
    let (_d, s, mut store) = setup();
    store.archive_project(s.project).unwrap();
    assert_eq!(resolve_project(&store, "CX").unwrap().id, s.project);
    let v = serde_json::to_value(task_view(&store, &s.cx1).unwrap()).unwrap();
    assert_eq!(v["project_archived"], true);
    assert_eq!(v["archived"], false);
}

#[test]
fn phase_by_name_or_unique_prefix() {
    let (_d, s, store) = setup();
    let scope = Scope::Project(s.project);
    let rev = s.phases.iter().find(|p| p.name == "Revisión").unwrap().id;
    assert_eq!(resolve_phase(&store, scope, "revis").unwrap(), rev);
    assert_eq!(resolve_phase(&store, scope, " REVISION ").unwrap(), rev);
    let m = invalid(resolve_phase(&store, scope, "en").unwrap_err());
    assert!(m.contains("En curso") && m.contains("Entrega"), "{m}");
    let m = invalid(resolve_phase(&store, scope, "zzz").unwrap_err());
    assert!(m.contains("Por hacer") && m.contains("Hecho"), "{m}");
}

#[test]
fn labels_and_people() {
    let (_d, s, store) = setup();
    let scope = Scope::Project(s.project);
    assert_eq!(
        resolve_labels(&store, scope, &["BUG".to_string()]).unwrap(),
        vec![s.label]
    );
    let m = invalid(resolve_labels(&store, scope, &["nope".to_string()]).unwrap_err());
    assert!(m.contains("nope") && m.contains("bug"), "{m}");
    assert_eq!(resolve_person(&store, " ana ").unwrap(), s.person);
    let m = invalid(resolve_person(&store, "Zed").unwrap_err());
    assert!(m.contains("Zed") && m.contains("Ana"), "{m}");
}

#[test]
fn task_view_shape() {
    let (_d, s, store) = setup();
    let v = serde_json::to_value(task_view(&store, &s.cx1).unwrap()).unwrap();
    assert_eq!(v["display_id"], "CX-1");
    assert_eq!(v["id"], s.cx1.id.to_string());
    assert_eq!(v["priority"], "high");
    assert_eq!(v["labels"], json!(["bug"]));
    assert_eq!(v["assignee"], "Ana");
    assert_eq!(v["phase"], "Por hacer");
    assert_eq!(v["phase_done"], false);
    assert_eq!(v["project"], "CX");
    assert_eq!(v["reminder"], "default");
    assert_eq!(v["archived"], false);
    assert_eq!(v["project_archived"], false);
    let g = serde_json::to_value(task_view(&store, &s.gen1).unwrap()).unwrap();
    assert!(g["project"].is_null());
    assert_eq!(g["project_archived"], false);
    assert_eq!(g["display_id"], "GEN-1");
}

#[test]
fn task_detail_and_project_views() {
    let (_d, s, mut store) = setup();
    store.add_checklist_item(s.cx1.id, "step").unwrap();
    store
        .add_dependency(
            s.cx1.id,
            strata_core::NewDependency::External {
                text: "vendor".into(),
            },
        )
        .unwrap();
    store
        .add_dependency(
            s.cx1.id,
            strata_core::NewDependency::Task { task_id: s.cx2.id },
        )
        .unwrap();
    let d = serde_json::to_value(task_detail(&store, &s.cx1).unwrap()).unwrap();
    assert_eq!(d["task"]["display_id"], "CX-1");
    assert_eq!(d["checklist"][0]["text"], "step");
    assert_eq!(d["checklist"][0]["done"], false);
    assert_eq!(d["dependencies"][0]["kind"], "external");
    assert_eq!(d["dependencies"][1]["kind"], "task");
    assert_eq!(d["pending_dependencies"], 2);

    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
    let p = store.project(s.project).unwrap();
    let pv = serde_json::to_value(project_view(&store, &p, today).unwrap()).unwrap();
    assert_eq!(pv["key"], "CX");
    assert_eq!(pv["collection"], "Work");
    assert_eq!(pv["phases"][0], json!({"name": "Por hacer", "done": false}));
    assert_eq!(pv["labels"], json!(["bug"]));
    assert_eq!(pv["summary"]["total"], 2);
    assert!(pv["summary"]["next_task"]
        .as_str()
        .unwrap()
        .starts_with("CX-"));
    let c = store.list_collections().unwrap().pop().unwrap();
    let cv = serde_json::to_value(collection_view(&store, &c).unwrap()).unwrap();
    assert_eq!(cv["projects"], json!(["CX"]));
    let n = store.create_note(Scope::General, "Hi").unwrap();
    let nv = serde_json::to_value(note_view(&store, &n).unwrap()).unwrap();
    assert_eq!(nv["scope"], "general");
    let n = store.create_note(Scope::Project(s.project), "Hi").unwrap();
    assert_eq!(
        serde_json::to_value(note_view(&store, &n).unwrap()).unwrap()["scope"],
        "CX"
    );
}

#[test]
fn rule_violation_message_lists_rules_and_force_hint() {
    let e = Error::RuleViolation(vec![
        Violation::OnlyFrom {
            allowed: vec!["A".into(), "B".into()],
        },
        Violation::WipLimit { limit: 3 },
        Violation::MissingField(RequiredField::StartDate),
        Violation::MissingField(RequiredField::Assignee),
        Violation::MissingField(RequiredField::DueDate),
        Violation::PendingDependencies(2),
    ]);
    let m = failed(from_core(e));
    for l in [
        "phase only accepts tasks from: A, B",
        "phase is at its WIP limit (3)",
        "required field missing: start date",
        "required field missing: assignee",
        "required field missing: due date",
        "task has 2 pending dependencies",
    ] {
        assert!(m.contains(l), "{m}");
    }
    assert!(m.ends_with(
        "Retry with force: true to move anyway; the override is recorded in the history."
    ));
    assert!(m.lines().count() >= 7);
    let _ = PhaseRules::default();
}

#[test]
fn other_error_messages() {
    let nf = Error::NotFound {
        kind: "checklist_items",
        id: "x".into(),
    };
    assert_eq!(failed(from_core(nf)), "checklist item not found: x");
    assert_eq!(
        failed(from_core(Error::NotFound {
            kind: "people",
            id: "x".into()
        })),
        "person not found: x"
    );
    assert_eq!(
        failed(from_core(Error::Archived)),
        "this project is archived (read-only); the user must restore it in the app"
    );
    assert_eq!(
        failed(from_core(Error::DependencyCycle)),
        "that dependency would create a cycle"
    );
    let bad = strata_core::Invalid { code: "internal", args: vec!["bad".into()] };
    assert_eq!(failed(from_core(Error::Validation(bad))), "bad");
    assert_eq!(
        failed(from_core(Error::InUse)),
        "data is being restored; try again in a moment"
    );
    assert!(
        failed(from_core(Error::Io(std::io::Error::other("boom")))).starts_with("storage error: ")
    );
}

#[test]
fn has_dependents_renders_display_ids() {
    let (_d, s, store) = setup();
    let e = Error::HasDependents(vec![s.cx2.id]);
    let m = failed(from_core_in(&store, e));
    assert_eq!(
        m,
        "other open tasks depend on this one (CX-2); retry with force: true to archive anyway"
    );
    let m = failed(from_core(Error::HasDependents(vec![s.cx2.id])));
    assert!(m.contains(&s.cx2.id.to_string()));
}

#[test]
fn dates_parse_and_reject() {
    let a = json!({"d": "2026-12-09", "bad": "2026-13-01", "dt": "2026-12-09T14:30", "n": 5, "b": true, "s": "x"});
    assert_eq!(date(&a, "d").unwrap().unwrap().to_string(), "2026-12-09");
    assert!(date(&a, "missing").unwrap().is_none());
    assert!(invalid(date(&a, "bad").unwrap_err()).contains("bad"));
    assert!(invalid(datetime(&a, "d").unwrap_err()).contains("YYYY-MM-DDTHH:MM"));
    assert_eq!(
        datetime(&a, "dt").unwrap().unwrap().to_string(),
        "2026-12-09 14:30:00"
    );
    assert_eq!(req_str(&a, "s").unwrap(), "x");
    assert!(invalid(req_str(&a, "zz").unwrap_err()).contains("zz"));
    assert!(invalid(req_str(&a, "n").unwrap_err()).contains("n"));
    assert_eq!(opt_str(&a, "s").unwrap(), Some("x"));
    assert_eq!(opt_bool(&a, "b").unwrap(), Some(true));
    assert_eq!(opt_u32(&a, "n").unwrap(), Some(5));
    assert!(opt_bool(&a, "s").is_err());
    assert!(opt_u32(&json!({"n": -1}), "n").is_err());
}
