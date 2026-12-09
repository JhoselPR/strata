//! Kanstra core: local-first personal task manager library.

mod db;
mod error;
mod history;
mod id;
mod model;
pub mod text;
mod ts;
mod write;

pub use db::{Origin, Store};
pub use error::{Error, Result};
pub use history::Event;
pub use id::Id;
pub use model::collection::{Collection, CollectionPatch, NewCollection};
pub use write::{Row, Tx};
