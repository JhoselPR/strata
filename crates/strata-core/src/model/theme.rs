//! Visual theme of a space: General's lives in the `theme.general` setting,
//! a project's in `projects.theme`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::model::{ensure_writable, validate_color};
use crate::{Error, Id, Project, Result, Scope, Store, Tx};

pub(crate) const GENERAL_KEY: &str = "theme.general";
/// Entity id of the history event recorded for General's theme (it has no row).
const GENERAL_MARKER: &str = "00000000-0000-0000-0000-000000000000";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Auto,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
pub enum Background {
    None,
    /// A theme color (see [`validate_theme_color`]).
    Color(String),
    /// Relative path of an existing attachment.
    Image(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub mode: ThemeMode,
    /// 1 to 3 theme colors (see [`validate_theme_color`]).
    pub colors: Vec<String>,
    /// `0.0..=1.0`.
    pub grain: f32,
    /// `0.0..=1.0`.
    pub intensity: f32,
    pub background: Background,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            mode: ThemeMode::Auto,
            colors: vec!["field:232,0.55".into()],
            grain: 0.2,
            intensity: 0.5,
            background: Background::None,
        }
    }
}

/// A theme color is an exact `#RRGGBB` or a color-field position `field:<H>,<V>`:
/// hue `H` an integer in `0..=359`, vividness `V` in `0..=1` with at most two
/// decimals. A field color is drawn by each app for the mode it shows.
pub fn validate_theme_color(color: &str) -> Result<()> {
    let Some(rest) = color.strip_prefix("field:") else {
        return validate_color(color);
    };
    let ok = rest.split_once(',').is_some_and(|(h, v)| {
        let hue_ok = !h.is_empty()
            && h.len() <= 3
            && h.chars().all(|c| c.is_ascii_digit())
            && h.parse::<u32>().is_ok_and(|h| h < 360);
        let (int, frac) = v.split_once('.').unwrap_or((v, ""));
        let viv_ok = !int.is_empty()
            && int.chars().all(|c| c.is_ascii_digit())
            && frac.len() <= 2
            && frac.chars().all(|c| c.is_ascii_digit())
            && !(v.contains('.') && frac.is_empty())
            && v.parse::<f64>().is_ok_and(|v| (0.0..=1.0).contains(&v));
        hue_ok && viv_ok
    });
    if ok {
        Ok(())
    } else {
        Err(Error::Validation(format!("theme color must be #RRGGBB or field:H,V: {color}")))
    }
}

/// Checks everything but whether a background image exists.
pub(crate) fn check_theme_values(theme: &Theme) -> Result<()> {
    if !(1..=3).contains(&theme.colors.len()) {
        return Err(Error::Validation("theme needs 1 to 3 colors".into()));
    }
    theme.colors.iter().try_for_each(|c| validate_theme_color(c))?;
    for (name, v) in [("grain", theme.grain), ("intensity", theme.intensity)] {
        if !(0.0..=1.0).contains(&v) {
            return Err(Error::Validation(format!("{name} must be within 0..=1")));
        }
    }
    if let Background::Color(c) = &theme.background {
        validate_theme_color(c)?;
    }
    Ok(())
}

/// General's stored theme, read inside a write.
pub(crate) fn general_theme_in(tx: &Tx<'_>) -> Result<Option<Value>> {
    tx.setting(GENERAL_KEY)
}

/// Sets General's theme setting plus the `settings` history event that undo/redo
/// replay. Does nothing if the stored value is already `theme`.
pub(crate) fn set_general_theme_in(tx: &mut Tx<'_>, theme: &Theme) -> Result<()> {
    // As stored (f32 text round-trips to a different f64), so
    // the event matches what a later read sees.
    let new: Value = serde_json::from_str(&serde_json::to_string(theme)?)?;
    let old = general_theme_in(tx)?;
    if old.as_ref() == Some(&new) {
        return Ok(());
    }
    tx.set_setting(GENERAL_KEY, &new)?;
    let marker: Id = GENERAL_MARKER.parse().expect("valid uuid");
    tx.record("settings", marker, GENERAL_KEY, json!(old), new)
}

impl Store {
    fn validate_theme(&self, theme: &Theme) -> Result<()> {
        check_theme_values(theme)?;
        if let Background::Image(rel) = &theme.background {
            if !self.attachment_path(rel)?.is_file() {
                return Err(Error::Validation(format!("attachment not found: {rel}")));
            }
        }
        Ok(())
    }

    /// Sets the scope's theme. A project's change is an undoable update; General's
    /// is a setting plus a `settings` history event that undo/redo replay.
    pub fn set_theme(&mut self, scope: Scope, theme: Theme) -> Result<()> {
        self.validate_theme(&theme)?;
        self.write("Cambiar tema", |tx| {
            ensure_writable(tx, scope)?;
            match scope {
                Scope::Project(id) => tx.update::<Project>(id, "theme", json!(theme)),
                Scope::General => set_general_theme_in(tx, &theme),
            }
        })
    }

    /// The scope's theme, or the default one when none was set.
    pub fn theme(&self, scope: Scope) -> Result<Theme> {
        let stored = match scope {
            Scope::General => self.get_setting(GENERAL_KEY)?,
            Scope::Project(id) => self.project(id)?.theme,
        };
        Ok(stored.unwrap_or_default())
    }
}
