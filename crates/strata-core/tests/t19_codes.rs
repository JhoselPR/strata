use strata_core::{Background, Error, Invalid, Origin, Scope, Store, Theme, ThemeMode, INVALID_CODES};

fn no_colors() -> Theme {
    Theme { mode: ThemeMode::Auto, colors: vec![], grain: 0.2, intensity: 0.5, background: Background::None }
}

#[test]
fn every_code_has_english_text() {
    for c in INVALID_CODES {
        let text = Invalid { code: c, args: vec!["x".into(); 4] }.english();
        assert!(!text.is_empty(), "{c}");
        assert!(!text.contains('{'), "{c}: {text}");
        assert_ne!(text, *c);
    }
}

#[test]
fn codes_are_unique() {
    let mut seen = std::collections::HashSet::new();
    for c in INVALID_CODES {
        assert!(seen.insert(c), "duplicate {c}");
    }
}

#[test]
fn theme_error_carries_code() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path(), Origin::User).unwrap();
    match s.set_theme(Scope::General, no_colors()) {
        Err(Error::Validation(i)) => {
            assert_eq!(i.code, "theme.colors_count");
            assert_eq!(i.english(), "theme needs 1 to 3 colors");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn display_keeps_english_message() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path(), Origin::User).unwrap();
    let err = s.set_theme(Scope::General, no_colors()).unwrap_err();
    assert_eq!(err.to_string(), "validation error: theme needs 1 to 3 colors");
}

#[test]
fn priority_from_number() {
    use strata_core::Priority;
    for (n, p) in [(0u8, Priority::None), (2, Priority::Medium), (4, Priority::Urgent)] {
        assert_eq!(Priority::try_from(n).unwrap(), p);
    }
    match Priority::try_from(9u8) {
        Err(Error::Validation(i)) => {
            assert_eq!(i.code, "priority.invalid");
            assert_eq!(i.args, vec!["9".to_string()]);
            assert_eq!(i.english(), "invalid priority: 9");
        }
        other => panic!("{other:?}"),
    }
}
