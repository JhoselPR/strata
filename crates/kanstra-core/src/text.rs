//! Text helpers for comparing names without regard to case or accents.

use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Lowercase, without diacritics (NFD, combining marks removed) and trimmed:
/// `" Revisión "` → `"revision"`.
pub fn normalize(s: &str) -> String {
    s.trim()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
}
