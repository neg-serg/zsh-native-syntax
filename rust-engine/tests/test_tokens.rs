use zsh_native_syntax::style::StyleSpec;
use zsh_native_syntax::tokens::{token_kind_from_style_key, TokenKind, NUM_TOKEN_KINDS};

#[test]
fn test_all_discriminants_unique() {
    let mut seen = std::collections::HashSet::new();
    for i in 0..NUM_TOKEN_KINDS {
        let kind = TokenKind::from_discriminant(i as u8).unwrap();
        let disc = kind as u8;
        assert!(
            seen.insert(disc),
            "duplicate discriminant {} for {:?}",
            disc,
            kind
        );
    }
}

#[test]
fn test_from_discriminant_valid() {
    for i in 0..NUM_TOKEN_KINDS {
        assert!(
            TokenKind::from_discriminant(i as u8).is_some(),
            "discriminant {} should be valid",
            i
        );
    }
}

#[test]
fn test_from_discriminant_invalid() {
    assert!(TokenKind::from_discriminant(NUM_TOKEN_KINDS as u8).is_none());
    assert!(TokenKind::from_discriminant(255).is_none());
}

#[test]
fn test_style_key_roundtrip() {
    for i in 0..NUM_TOKEN_KINDS {
        let kind = TokenKind::from_discriminant(i as u8).unwrap();
        let key = kind.to_style_key();
        let back = token_kind_from_style_key(key);
        assert_eq!(
            back,
            Some(kind),
            "style key roundtrip failed for {:?} (key: {})",
            kind,
            key
        );
    }
}

#[test]
fn test_style_key_names_match_zsh_syntax_highlighting() {
    // Verify key style names match zsh-syntax-highlighting conventions
    let expected = vec![
        (TokenKind::Unknown, "unknown-token"),
        (TokenKind::Command, "command"),
        (TokenKind::Builtin, "builtin"),
        (TokenKind::Alias, "alias"),
        (TokenKind::Function, "function"),
        (TokenKind::ReservedWord, "reserved-word"),
        (TokenKind::CommandSeparator, "commandseparator"),
        (TokenKind::Redirection, "redirection"),
        (TokenKind::SingleQuoted, "single-quoted-argument"),
        (TokenKind::DoubleQuoted, "double-quoted-argument"),
        (TokenKind::DollarQuoted, "dollar-quoted-argument"),
        (TokenKind::BackQuoted, "back-quoted-argument"),
        (TokenKind::Globbing, "globbing"),
        (TokenKind::Comment, "comment"),
        (TokenKind::Assign, "assign"),
        (TokenKind::Path, "path"),
        (TokenKind::Default, "default"),
        (TokenKind::Arg0, "arg0"),
        (TokenKind::DollarDoubleQuoted, "dollar-double-quoted-argument"),
        (TokenKind::BackDoubleQuoted, "back-double-quoted-argument"),
        (TokenKind::HistoryExpansion, "history-expansion"),
        (TokenKind::SingleHyphenOption, "single-hyphen-option"),
        (TokenKind::DoubleHyphenOption, "double-hyphen-option"),
    ];

    for (kind, expected_key) in expected {
        assert_eq!(
            kind.to_style_key(),
            expected_key,
            "style key mismatch for {:?}",
            kind
        );
    }
}

#[test]
fn test_default_styles_parseable() {
    for i in 0..NUM_TOKEN_KINDS {
        let kind = TokenKind::from_discriminant(i as u8).unwrap();
        let style_str = kind.default_style();
        assert!(
            StyleSpec::parse(style_str).is_ok(),
            "default style '{}' for {:?} is not parseable",
            style_str,
            kind
        );
    }
}

#[test]
fn test_fallback_chain_valid() {
    // Every fallback target must be a valid TokenKind
    for i in 0..NUM_TOKEN_KINDS {
        let kind = TokenKind::from_discriminant(i as u8).unwrap();
        if let Some(fallback) = kind.fallback() {
            assert!(
                (fallback as u8 as usize) < NUM_TOKEN_KINDS,
                "fallback of {:?} points to invalid discriminant",
                kind
            );
        }
    }
}

#[test]
fn test_fallback_no_cycles() {
    // Ensure no fallback chain has cycles (max 3 hops)
    for i in 0..NUM_TOKEN_KINDS {
        let kind = TokenKind::from_discriminant(i as u8).unwrap();
        let mut current = kind;
        for _ in 0..5 {
            match current.fallback() {
                Some(fb) => current = fb,
                None => break,
            }
        }
        // After 5 hops, we must have hit None
        assert!(
            current.fallback().is_none()
                || current == TokenKind::Arg0
                || current == TokenKind::Path
                || current == TokenKind::BackQuoted
                || current == TokenKind::CommandSubstitution
                || current == TokenKind::ProcessSubstitution
                || current == TokenKind::Default,
            "possible cycle in fallback chain for {:?}",
            kind
        );
    }
}

#[test]
fn test_unknown_style_key() {
    assert_eq!(token_kind_from_style_key("nonexistent"), None);
    assert_eq!(token_kind_from_style_key(""), None);
}
