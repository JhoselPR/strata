//! Text helpers for comparing names without regard to case or accents.

use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Trimmed, lowercase and without diacritics (lowercased first, then NFD with
/// combining marks removed, so "İ" → "i̇" → "i"): `" Revisión "` → `"revision"`.
pub fn normalize(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}
