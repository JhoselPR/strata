//! Strata core: local-first personal task manager library.

mod backup;
mod db;
mod error;
mod export;
mod history;
mod id;
mod invalid;
mod model;
mod queries;
mod quick_add;
mod reminders;
mod rules;
mod search;
pub mod text;
mod ts;
mod undo;
mod write;

#[cfg(feature = "test-support")]
pub use backup::fail_restore_at_step_for_tests;
pub use backup::prune_backups;
pub use db::{Origin, Store};
pub use error::{Error, Result};
pub use invalid::{Invalid, INVALID_CODES};
pub use undo::{undo_english, UNDO_CODES};
pub use export::{ExportScope, ImportReport};
pub use history::Event;
pub use id::Id;
pub use model::checklist::ChecklistItem;
pub use model::collection::{Collection, CollectionPatch, NewCollection};
pub use model::dependency::{Dependency, DependencyKind, DependencyView, NewDependency};
pub use model::label::Label;
pub use model::note::{extract_task_links, Note, NotePatch};
pub use model::person::Person;
pub use model::phase::{Locale, Phase, PhasePatch, Scope};
pub use model::project::{Archived, Fact, Link, NewProject, Project, ProjectPatch};
pub use model::task::{MoveTo, NewTask, Priority, Task, TaskPatch};
pub use model::theme::{validate_theme_color, Background, Theme, ThemeMode};
pub use queries::{CalendarItem, ProjectSummary, TaskQuery, TaskStats};
pub use quick_add::{parse_quick_add, QuickAdd, QuickAddPreview};
pub use reminders::{ReminderSetting, ScheduledReminder};
pub use rules::{PhaseRules, RequiredField, Violation};
pub use search::{SearchHit, SearchKind};
// The raw write API is internal: the app and the MCP server go through `Store`
// methods. The crate's own integration tests reach it with `test-support`.
#[cfg(feature = "test-support")]
pub use write::{Row, Tx};
#[cfg(not(feature = "test-support"))]
pub(crate) use write::{Row, Tx};
