//! Validation failures as stable codes plus arguments, so each app can show them
//! in its own language. `english` gives the text the MCP server and logs use.

use crate::Error;

/// A validation failure: a code from [`INVALID_CODES`] and its arguments, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid {
    pub code: &'static str,
    pub args: Vec<String>,
}

/// Every code with its English template; `{0}`, `{1}`… are the arguments.
const TABLE: &[(&str, &str)] = &[
    ("internal", "{0}"),
    ("origin.unknown", "unknown origin: {0}"),
    ("search.kind_unknown", "unknown search kind: {0}"),
    ("person.exists", "person already exists: {0}"),
    ("label.exists", "label already exists: {0}"),
    ("phase.exists", "phase already exists: {0}"),
    ("field.empty", "{0} cannot be empty"),
    ("color.invalid", "color must be #RRGGBB: {0}"),
    ("task.date_range", "{0} {1} is outside {2}..={3}"),
    ("task.start_after_due", "start_date {0} is after due_date {1}"),
    ("task.label_scope", "label {0} belongs to another scope"),
    ("task.phase_scope", "phase {0} belongs to another scope"),
    ("task.numbers_exhausted", "no task numbers left in this scope"),
    ("task.not_in_phase", "task {0} is not in the target phase"),
    ("priority.invalid", "invalid priority: {0}"),
    ("task.same_scope", "task is already in that scope"),
    ("task.before_itself", "a task cannot go before itself"),
    ("scope.no_phases", "scope has no phases"),
    ("scope.no_done_phase", "scope has no done phase"),
    ("scope.invalid", "invalid scope: {0}"),
    ("date.invalid", "invalid date: {0}"),
    ("id.invalid", "invalid id: {0}"),
    ("locale.invalid", "unknown locale: {0}"),
    ("week.out_of_range", "no full week around {0}"),
    ("dependency.self", "a task cannot depend on itself"),
    ("dependency.cross_scope", "a task can only depend on tasks of its own scope"),
    ("dependency.resolves_by_phase", "a task dependency resolves when its target is done"),
    ("reminder.hour_range", "hour out of range: {0}"),
    ("reminder.default_not_default", "the default reminder cannot be Default"),
    ("phase.delete_into_itself", "cannot move tasks to the phase being deleted"),
    ("phase.target_scope", "target phase belongs to another scope"),
    ("phase.delete_last", "cannot delete the last phase of a scope"),
    ("phase.wip_min", "wip_limit must be at least 1 (use None for no limit)"),
    ("phase.only_from_self", "only_from cannot include the phase itself"),
    ("phase.only_from_scope", "phase {0} belongs to another scope"),
    ("collection.delete_into_itself", "cannot move projects to the collection being deleted"),
    ("theme.color_invalid", "theme color must be #RRGGBB, exact:#RRGGBB or field:H,V: {0}"),
    ("theme.colors_count", "theme needs 1 to 3 colors"),
    ("theme.range", "{0} must be within 0..=1"),
    ("attachment.not_found", "attachment not found: {0}"),
    ("attachment.extension", "extension not allowed: {0}"),
    ("attachment.path_invalid", "invalid attachment path: {0}"),
    ("backup.missing_db", "no strata.db in backup: {0}"),
    ("backup.corrupt", "backup is corrupt: {0}"),
    ("export.invalid", "{0}"),
];

/// All validation codes, for tests and the apps' string catalogs.
pub const INVALID_CODES: &[&str] = &{
    let mut out = [""; TABLE.len()];
    let mut i = 0;
    while i < TABLE.len() {
        out[i] = TABLE[i].0;
        i += 1;
    }
    out
};

impl Invalid {
    /// The English text, with the arguments in place.
    pub fn english(&self) -> String {
        let template = TABLE
            .iter()
            .find(|(c, _)| *c == self.code)
            .map_or(self.code, |(_, t)| *t);
        let mut out = template.to_owned();
        for (i, arg) in self.args.iter().enumerate() {
            out = out.replace(&format!("{{{i}}}"), arg);
        }
        out
    }
}

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.english())
    }
}

/// A `Validation` error with `code` (one of [`INVALID_CODES`]) and its arguments.
pub(crate) fn invalid<I, T>(code: &'static str, args: I) -> Error
where
    I: IntoIterator<Item = T>,
    T: ToString,
{
    debug_assert!(INVALID_CODES.contains(&code), "unknown validation code {code}");
    Error::Validation(Invalid { code, args: args.into_iter().map(|a| a.to_string()).collect() })
}

/// `invalid` for a code without arguments.
pub(crate) fn invalid0(code: &'static str) -> Error {
    invalid::<[&str; 0], &str>(code, [])
}
