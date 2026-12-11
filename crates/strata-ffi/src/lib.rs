//! UniFFI bridge over `strata-core` for the macOS app.
//!
//! Conventions: ids travel as UUID strings, dates as `YYYY-MM-DD` strings and a
//! space as `scope: Option<String>` (`None` is General, `Some(id)` a project).
//! Every method is a thin conversion over one core call.

use std::path::Path;
use std::str::FromStr;
use std::sync::{Arc, Mutex};

use chrono::NaiveDate;
use strata_core::{
    Background, Collection, CollectionPatch, Error, Id, NewCollection, NewProject, Origin,
    Project, ProjectPatch, ReminderSetting, Scope, Store, Theme, ThemeMode,
};

uniffi::setup_scaffolding!();

// ---------------------------------------------------------------- errors

#[derive(Debug, uniffi::Error)]
pub enum StrataError {
    NotFound { kind: String, id: String },
    /// `code` is one of `invalid_codes()`; `message` is the English text.
    Validation { code: String, args: Vec<String>, message: String },
    InvalidKey { message: String },
    DuplicateKey { message: String },
    Archived,
    DependencyCycle,
    /// Each entry is `"CX-3 Title"`.
    HasDependents { tasks: Vec<String> },
    CollectionNotEmpty,
    NotArchived,
    UndoConflict,
    InUse,
    RuleViolation { violations: Vec<ViolationRecord> },
    Other { message: String },
}

/// One broken phase rule.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum ViolationRecord {
    /// `allowed` holds phase names, in phase order.
    OnlyFrom { allowed: Vec<String> },
    WipLimit { limit: u32 },
    /// `field` is `assignee`, `start_date` or `due_date`.
    MissingField { field: String },
    PendingDependencies { count: u32 },
}

impl From<strata_core::Violation> for ViolationRecord {
    fn from(v: strata_core::Violation) -> Self {
        use strata_core::{RequiredField, Violation};
        match v {
            Violation::OnlyFrom { allowed } => ViolationRecord::OnlyFrom { allowed },
            Violation::WipLimit { limit } => ViolationRecord::WipLimit { limit },
            Violation::MissingField(f) => ViolationRecord::MissingField {
                field: match f {
                    RequiredField::Assignee => "assignee",
                    RequiredField::StartDate => "start_date",
                    RequiredField::DueDate => "due_date",
                }
                .into(),
            },
            Violation::PendingDependencies(count) => ViolationRecord::PendingDependencies { count },
        }
    }
}

fn validation(code: &'static str, arg: &str) -> StrataError {
    let i = strata_core::Invalid { code, args: vec![arg.to_owned()] };
    StrataError::Validation { code: code.into(), args: i.args.clone(), message: i.english() }
}

/// Every validation code the core can return, for the app's catalog tests.
#[uniffi::export]
pub fn invalid_codes() -> Vec<String> {
    strata_core::INVALID_CODES.iter().map(|c| (*c).to_owned()).collect()
}

/// Every undo-label code, for the app's catalog tests.
#[uniffi::export]
pub fn undo_codes() -> Vec<String> {
    strata_core::UNDO_CODES.iter().map(|c| (*c).to_owned()).collect()
}

impl std::fmt::Display for StrataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for StrataError {}

impl From<Error> for StrataError {
    fn from(e: Error) -> Self {
        // Without a store the dependents cannot be named; `with` and
        // `error_from_core` resolve them.
        match e {
            Error::NotFound { kind, id } => StrataError::NotFound { kind: kind.to_string(), id },
            Error::Validation(i) => StrataError::Validation {
                code: i.code.into(),
                message: i.english(),
                args: i.args,
            },
            Error::InvalidKey(message) => StrataError::InvalidKey { message },
            Error::DuplicateKey(message) => StrataError::DuplicateKey { message },
            Error::RuleViolation(v) => StrataError::RuleViolation {
                violations: v.into_iter().map(Into::into).collect(),
            },
            Error::CollectionNotEmpty => StrataError::CollectionNotEmpty,
            Error::NotArchived => StrataError::NotArchived,
            Error::Archived => StrataError::Archived,
            Error::UndoConflict => StrataError::UndoConflict,
            Error::InUse => StrataError::InUse,
            Error::DependencyCycle => StrataError::DependencyCycle,
            Error::HasDependents(ids) => StrataError::HasDependents {
                tasks: ids.iter().map(|i| i.to_string()).collect(),
            },
            e @ (Error::UnsupportedFormat(_)
            | Error::Db(_)
            | Error::Io(_)
            | Error::Json(_)
            | Error::Zip(_)) => StrataError::Other { message: e.to_string() },
        }
    }
}

/// Converts a core error, naming the dependents of `HasDependents` as
/// `"<display id> <title>"` (the raw id when a task cannot be read).
pub fn error_from_core(store: &Store, e: Error) -> StrataError {
    match e {
        Error::HasDependents(ids) => StrataError::HasDependents {
            tasks: ids
                .iter()
                .map(|id| match store.task(*id) {
                    Ok(t) => match store.display_id(&t) {
                        Ok(d) => format!("{d} {}", t.title),
                        Err(_) => t.title,
                    },
                    Err(_) => id.to_string(),
                })
                .collect(),
        },
        e => e.into(),
    }
}

type Res<T> = Result<T, StrataError>;

// --------------------------------------------------------------- records

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CollectionRecord {
    pub id: String,
    pub name: String,
    pub symbol: String,
    pub color: String,
    pub sort: f64,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LinkRecord {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FactRecord {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ProjectRecord {
    pub id: String,
    pub collection_id: String,
    pub name: String,
    pub key: String,
    pub symbol: String,
    pub pinned: bool,
    pub archived: bool,
    pub description_md: String,
    pub links: Vec<LinkRecord>,
    pub facts: Vec<FactRecord>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct NextTaskRecord {
    pub display_id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SummaryRecord {
    pub open: u32,
    pub due_this_week: u32,
    pub next_task: Option<NextTaskRecord>,
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ThemeModeRecord {
    Auto,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum BackgroundRecord {
    None,
    Color { hex: String },
    Image { path: String },
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ThemeRecord {
    pub mode: ThemeModeRecord,
    pub colors: Vec<String>,
    pub grain: f32,
    pub intensity: f32,
    pub background: BackgroundRecord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ReminderRecord {
    Default,
    Off,
    DaysBefore { days: u8 },
}

impl From<Collection> for CollectionRecord {
    fn from(c: Collection) -> Self {
        CollectionRecord {
            id: c.id.to_string(),
            name: c.name,
            symbol: c.symbol,
            color: c.color,
            sort: c.sort,
        }
    }
}

impl From<Project> for ProjectRecord {
    fn from(p: Project) -> Self {
        ProjectRecord {
            id: p.id.to_string(),
            collection_id: p.collection_id.to_string(),
            name: p.name,
            key: p.key,
            symbol: p.symbol,
            pinned: p.pinned,
            archived: p.archived_at.is_some(),
            description_md: p.description_md,
            links: p
                .links
                .into_iter()
                .map(|l| LinkRecord { title: l.title, url: l.url })
                .collect(),
            facts: p
                .facts
                .into_iter()
                .map(|f| FactRecord { key: f.key, value: f.value })
                .collect(),
        }
    }
}

impl From<Theme> for ThemeRecord {
    fn from(t: Theme) -> Self {
        ThemeRecord {
            mode: match t.mode {
                ThemeMode::Auto => ThemeModeRecord::Auto,
                ThemeMode::Light => ThemeModeRecord::Light,
                ThemeMode::Dark => ThemeModeRecord::Dark,
            },
            colors: t.colors,
            grain: t.grain,
            intensity: t.intensity,
            background: match t.background {
                Background::None => BackgroundRecord::None,
                Background::Color(hex) => BackgroundRecord::Color { hex },
                Background::Image(path) => BackgroundRecord::Image { path },
            },
        }
    }
}

impl From<ThemeRecord> for Theme {
    fn from(t: ThemeRecord) -> Self {
        Theme {
            mode: match t.mode {
                ThemeModeRecord::Auto => ThemeMode::Auto,
                ThemeModeRecord::Light => ThemeMode::Light,
                ThemeModeRecord::Dark => ThemeMode::Dark,
            },
            colors: t.colors,
            grain: t.grain,
            intensity: t.intensity,
            background: match t.background {
                BackgroundRecord::None => Background::None,
                BackgroundRecord::Color { hex } => Background::Color(hex),
                BackgroundRecord::Image { path } => Background::Image(path),
            },
        }
    }
}

impl From<ReminderSetting> for ReminderRecord {
    fn from(r: ReminderSetting) -> Self {
        match r {
            ReminderSetting::Default => ReminderRecord::Default,
            ReminderSetting::Off => ReminderRecord::Off,
            ReminderSetting::DaysBefore(days) => ReminderRecord::DaysBefore { days },
        }
    }
}

impl From<ReminderRecord> for ReminderSetting {
    fn from(r: ReminderRecord) -> Self {
        match r {
            ReminderRecord::Default => ReminderSetting::Default,
            ReminderRecord::Off => ReminderSetting::Off,
            ReminderRecord::DaysBefore { days } => ReminderSetting::DaysBefore(days),
        }
    }
}

// ------------------------------------------------------------ conversions

fn id(s: &str) -> Res<Id> {
    Id::from_str(s).map_err(|_| validation("id.invalid", s))
}

fn scope(s: Option<String>) -> Res<Scope> {
    Ok(match s {
        None => Scope::General,
        Some(s) => Scope::Project(id(&s)?),
    })
}

fn date(s: &str) -> Res<NaiveDate> {
    NaiveDate::from_str(s)
        .map_err(|_| validation("date.invalid", s))
}

// ----------------------------------------------------------------- object

/// The app's handle on the core store. All calls are serialized by a mutex.
#[derive(uniffi::Object)]
pub struct StrataStore {
    store: Mutex<Store>,
}

impl StrataStore {
    fn open_with(data_dir: String, origin: Origin, locale: Option<String>) -> Res<Arc<Self>> {
        let locale = match locale.as_deref() {
            None => None,
            Some("en") => Some(strata_core::Locale::En),
            Some("es") => Some(strata_core::Locale::Es),
            Some(other) => return Err(validation("locale.invalid", other)),
        };
        let store = Store::open_with_locale(Path::new(&data_dir), origin, locale)?;
        Ok(Arc::new(StrataStore { store: Mutex::new(store) }))
    }

    /// Locks per call; a poisoned mutex becomes `Other`.
    fn with<T>(&self, f: impl FnOnce(&mut Store) -> strata_core::Result<T>) -> Res<T> {
        let mut guard = self
            .store
            .lock()
            .map_err(|_| StrataError::Other { message: "store lock poisoned".into() })?;
        f(&mut guard).map_err(|e| error_from_core(&guard, e))
    }
}

#[uniffi::export]
impl StrataStore {
    /// Opens the store as the user (the app's only mode). `locale` (`"en"`/`"es"`)
    /// is stored for the default phases; `None` keeps the stored one.
    #[uniffi::constructor]
    pub fn open(data_dir: String, locale: Option<String>) -> Res<Arc<Self>> {
        Self::open_with(data_dir, Origin::User, locale)
    }

    /// Opens the store with `Origin::Mcp`: for tests and tools; the app never uses it.
    #[uniffi::constructor]
    pub fn open_as_agent(data_dir: String) -> Res<Arc<Self>> {
        Self::open_with(data_dir, Origin::Mcp, None)
    }

    // Reads and settings

    pub fn data_dir(&self) -> String {
        match self.store.lock() {
            Ok(s) => s.data_dir().to_string_lossy().into_owned(),
            Err(e) => e.into_inner().data_dir().to_string_lossy().into_owned(),
        }
    }

    /// The stored locale, `"en"` or `"es"`.
    pub fn locale(&self) -> Res<String> {
        self.with(|s| s.locale()).map(|l| match l {
            strata_core::Locale::En => "en".into(),
            strata_core::Locale::Es => "es".into(),
        })
    }

    pub fn data_version(&self) -> Res<i64> {
        self.with(|s| s.data_version())
    }

    pub fn get_ui_state(&self, key: String) -> Res<Option<String>> {
        self.with(|s| s.get_ui_state(&key))
    }

    pub fn set_ui_state(&self, key: String, json: String) -> Res<()> {
        self.with(|s| s.set_ui_state(&key, &json))
    }

    pub fn reminder_hour(&self) -> Res<u8> {
        self.with(|s| s.reminder_hour())
    }

    pub fn set_reminder_hour(&self, hour: u8) -> Res<()> {
        self.with(|s| s.set_reminder_hour(hour))
    }

    pub fn default_reminder(&self) -> Res<ReminderRecord> {
        self.with(|s| s.default_reminder()).map(Into::into)
    }

    pub fn set_default_reminder(&self, setting: ReminderRecord) -> Res<()> {
        self.with(|s| s.set_default_reminder(setting.into()))
    }

    // Collections

    pub fn list_collections(&self) -> Res<Vec<CollectionRecord>> {
        Ok(self.with(|s| s.list_collections())?.into_iter().map(Into::into).collect())
    }

    pub fn create_collection(
        &self,
        name: String,
        symbol: String,
        color: String,
    ) -> Res<CollectionRecord> {
        self.with(|s| s.create_collection(NewCollection { name, symbol, color })).map(Into::into)
    }

    pub fn update_collection(
        &self,
        id_: String,
        name: Option<String>,
        symbol: Option<String>,
        color: Option<String>,
    ) -> Res<CollectionRecord> {
        let cid = id(&id_)?;
        self.with(|s| s.update_collection(cid, CollectionPatch { name, symbol, color }))
            .map(Into::into)
    }

    pub fn reorder_collection(&self, id_: String, index: u32) -> Res<()> {
        let cid = id(&id_)?;
        self.with(|s| s.reorder_collection(cid, index as usize))
    }

    pub fn delete_collection(&self, id_: String, move_projects_to: Option<String>) -> Res<()> {
        let cid = id(&id_)?;
        let to = move_projects_to.as_deref().map(id).transpose()?;
        self.with(|s| s.delete_collection(cid, to))
    }

    // Projects

    pub fn list_projects(&self, include_archived: bool) -> Res<Vec<ProjectRecord>> {
        Ok(self.with(|s| s.list_projects(include_archived))?.into_iter().map(Into::into).collect())
    }

    pub fn project(&self, id_: String) -> Res<ProjectRecord> {
        let pid = id(&id_)?;
        self.with(|s| s.project(pid)).map(Into::into)
    }

    pub fn create_project(
        &self,
        collection_id: String,
        name: String,
        key: String,
        symbol: String,
    ) -> Res<ProjectRecord> {
        let collection_id = id(&collection_id)?;
        self.with(|s| s.create_project(NewProject { collection_id, name, key, symbol }))
            .map(Into::into)
    }

    pub fn update_project(
        &self,
        id_: String,
        name: Option<String>,
        symbol: Option<String>,
    ) -> Res<ProjectRecord> {
        let pid = id(&id_)?;
        self.with(|s| {
            s.update_project(pid, ProjectPatch { name, symbol, ..Default::default() })
        })
        .map(Into::into)
    }

    pub fn set_project_pinned(&self, id_: String, pinned: bool) -> Res<ProjectRecord> {
        let pid = id(&id_)?;
        self.with(|s| s.set_project_pinned(pid, pinned)).map(Into::into)
    }

    pub fn move_project_to_collection(
        &self,
        id_: String,
        collection_id: String,
    ) -> Res<ProjectRecord> {
        let pid = id(&id_)?;
        let cid = id(&collection_id)?;
        self.with(|s| s.move_project_to_collection(pid, cid)).map(Into::into)
    }

    pub fn archive_project(&self, id_: String) -> Res<ProjectRecord> {
        let pid = id(&id_)?;
        self.with(|s| s.archive_project(pid)).map(Into::into)
    }

    pub fn restore_project(&self, id_: String) -> Res<ProjectRecord> {
        let pid = id(&id_)?;
        self.with(|s| s.restore_project(pid)).map(Into::into)
    }

    pub fn list_archived_projects(&self) -> Res<Vec<ProjectRecord>> {
        Ok(self.with(|s| s.archived_projects())?.into_iter().map(Into::into).collect())
    }

    // Summary, themes and attachments

    pub fn project_summary(&self, scope_: Option<String>, today: String) -> Res<SummaryRecord> {
        let scope = scope(scope_)?;
        let today = date(&today)?;
        self.with(|s| {
            let sum = s.project_summary(scope, today)?;
            let next_task = match sum.next_task {
                None => None,
                Some(tid) => {
                    let task = s.task(tid)?;
                    Some(NextTaskRecord { display_id: s.display_id(&task)?, title: task.title })
                }
            };
            Ok(SummaryRecord {
                open: sum.open,
                due_this_week: sum.due_this_week,
                next_task,
                done: sum.done,
                total: sum.total,
            })
        })
    }

    pub fn theme(&self, scope_: Option<String>) -> Res<ThemeRecord> {
        let scope = scope(scope_)?;
        self.with(|s| s.theme(scope)).map(Into::into)
    }

    pub fn set_theme(&self, scope_: Option<String>, theme: ThemeRecord) -> Res<()> {
        let scope = scope(scope_)?;
        self.with(|s| s.set_theme(scope, theme.into()))
    }

    pub fn import_attachment(&self, bytes: Vec<u8>, ext: String) -> Res<String> {
        self.with(|s| s.import_attachment(&bytes, &ext))
    }

    pub fn attachment_path(&self, rel: String) -> Res<String> {
        self.with(|s| s.attachment_path(&rel)).map(|p| p.to_string_lossy().into_owned())
    }

    // Undo

    pub fn undo(&self) -> Res<Option<String>> {
        self.with(|s| s.undo())
    }

    pub fn redo(&self) -> Res<Option<String>> {
        self.with(|s| s.redo())
    }

    pub fn undo_label(&self) -> Res<Option<String>> {
        self.with(|s| s.undo_label())
    }

    pub fn redo_label(&self) -> Res<Option<String>> {
        self.with(|s| s.redo_label())
    }
}
