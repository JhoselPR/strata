use crate::{Id, Violation};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{kind} not found: {id}")]
    NotFound { kind: &'static str, id: String },
    #[error("validation error: {0}")]
    Validation(crate::invalid::Invalid),
    #[error("invalid key: {0}")]
    InvalidKey(String),
    #[error("duplicate key: {0}")]
    DuplicateKey(String),
    #[error("rule violation: {0:?}")]
    RuleViolation(Vec<Violation>),
    #[error("dependency cycle")]
    DependencyCycle,
    #[error("has dependents: {0:?}")]
    HasDependents(Vec<Id>),
    #[error("collection is not empty")]
    CollectionNotEmpty,
    #[error("not archived")]
    NotArchived,
    #[error("archived")]
    Archived,
    #[error("undo conflict")]
    UndoConflict,
    #[error("unsupported format version: {0}")]
    UnsupportedFormat(u32),
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    /// A restore was refused because a `Store` (of any process) has the data open.
    #[error("data is in use by an open store")]
    InUse,
    #[error("zip error: {0}")]
    Zip(String),
}

pub type Result<T> = std::result::Result<T, Error>;
