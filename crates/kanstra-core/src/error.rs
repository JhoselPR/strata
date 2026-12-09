use crate::Id;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{kind} not found: {id}")]
    NotFound { kind: &'static str, id: String },
    #[error("validation error: {0}")]
    Validation(String),
    #[error("invalid key: {0}")]
    InvalidKey(String),
    #[error("duplicate key: {0}")]
    DuplicateKey(String),
    // Placeholder: Task 6 replaces `String` with the real `Violation` type.
    #[error("rule violation: {0:?}")]
    RuleViolation(Vec<String>),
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
    #[error("zip error: {0}")]
    Zip(String),
}

pub type Result<T> = std::result::Result<T, Error>;
