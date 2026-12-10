//! Domain entities stored through `Tx`, plus validation and ordering shared by them.

pub mod checklist;
pub mod collection;
pub mod dependency;
pub mod label;
pub mod note;
pub mod person;
pub mod phase;
pub mod project;
pub mod task;
pub mod theme;

use crate::{Error, Id, Project, Result, Scope, Task, Tx};

/// Fails with `Archived` if `scope` is a project that is archived. Every mutation
/// that touches a project or anything inside it calls this first.
pub(crate) fn ensure_writable(tx: &Tx<'_>, scope: Scope) -> Result<()> {
    if let Scope::Project(id) = scope {
        if tx.get::<Project>(id)?.archived_at.is_some() {
            return Err(Error::Archived);
        }
    }
    Ok(())
}

/// Reads the task and checks that its scope is writable.
pub(crate) fn writable_task(tx: &Tx<'_>, task_id: Id) -> Result<Task> {
    let task = tx.get::<Task>(task_id)?;
    ensure_writable(tx, task.scope)?;
    Ok(task)
}

/// Trims `value`; an empty result is a validation error naming `field`.
pub(crate) fn non_empty(field: &str, value: &str) -> Result<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(Error::Validation(format!("{field} cannot be empty")));
    }
    Ok(trimmed.to_owned())
}

/// Accepts only `#RRGGBB` (hex digits, any case).
pub(crate) fn validate_color(color: &str) -> Result<()> {
    let ok = color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit());
    if ok {
        Ok(())
    } else {
        Err(Error::Validation(format!("color must be #RRGGBB: {color}")))
    }
}

/// Sort key for an item placed at `index` among `sorted` (the other items' keys,
/// ascending). Between two neighbours: the midpoint; at the end: max + 1.0; at the
/// start: min - 1.0; alone: 1.0. `index` past the end means the end.
pub(crate) fn sort_at(sorted: &[f64], index: usize) -> f64 {
    let index = index.min(sorted.len());
    let prev = index.checked_sub(1).map(|i| sorted[i]);
    match (prev, sorted.get(index)) {
        (None, None) => 1.0,
        (Some(prev), None) => prev + 1.0,
        (None, Some(next)) => next - 1.0,
        (Some(prev), Some(next)) => (prev + next) / 2.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_at_places_between_and_at_ends() {
        assert_eq!(sort_at(&[], 0), 1.0);
        assert_eq!(sort_at(&[1.0, 2.0], 0), 0.0);
        assert_eq!(sort_at(&[1.0, 2.0], 1), 1.5);
        assert_eq!(sort_at(&[1.0, 2.0], 2), 3.0);
        assert_eq!(sort_at(&[1.0, 2.0], 99), 3.0);
    }

    #[test]
    fn colors_must_be_hex_rgb() {
        assert!(validate_color("#3b82F6").is_ok());
        for bad in ["red", "#12345", "#1234567", "#12345G", "3B82F6", "#ÁÁÁ"] {
            assert!(validate_color(bad).is_err(), "{bad}");
        }
    }
}
