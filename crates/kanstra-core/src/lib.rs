//! Kanstra core: local-first personal task manager library.

mod db;
mod error;
mod id;

pub use db::{Origin, Store};
pub use error::{Error, Result};
pub use id::Id;
