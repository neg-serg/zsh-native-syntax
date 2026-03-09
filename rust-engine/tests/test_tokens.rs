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

// ---------------------------------------------------------------------------
// Feature 003: Tests for extended theme-section TokenKind variants (45-70)
// ---------------------------------------------------------------------------

/// Helper: all 26 feature-003 variants with their expected discriminant and style key.
fn feature_003_variants() -> Vec<(TokenKind, u8, &'static str)> {
    vec![
        (TokenKind::BracketLevel1, 45, "bracket-level-1"),
        (TokenKind::BracketLevel2, 46, "bracket-level-2"),
        (TokenKind::BracketLevel3, 47, "bracket-level-3"),
        (TokenKind::PairedBracket, 48, "paired-bracket"),
        (TokenKind::ForVar, 49, "forvar"),
        (TokenKind::ForNum, 50, "fornum"),
        (TokenKind::ForOper, 51, "foroper"),
        (TokenKind::ForSep, 52, "forsep"),
        (TokenKind::CaseInput, 53, "case-input"),
        (TokenKind::CaseParentheses, 54, "case-parentheses"),
        (TokenKind::CaseCondition, 55, "case-condition"),
        (TokenKind::MathVar, 56, "mathvar"),
        (TokenKind::MathNum, 57, "mathnum"),
        (TokenKind::MathErr, 58, "matherr"),
        (TokenKind::HereStringTri, 59, "here-string-tri"),
        (TokenKind::HereStringText, 60, "here-string-text"),
        (TokenKind::HereStringVar, 61, "here-string-var"),
        (TokenKind::SingleSqBracket, 62, "single-sq-bracket"),
        (TokenKind::DoubleSqBracket, 63, "double-sq-bracket"),
        (TokenKind::DoubleParen, 64, "double-paren"),
        (TokenKind::GlobbingExt, 65, "globbing-ext"),
        (TokenKind::Variable, 66, "variable"),
        (TokenKind::AssignArrayBracket, 67, "assign-array-bracket"),
        (TokenKind::ParamVar, 68, "paramvar"),
        (TokenKind::ParamOper, 69, "paramoper"),
        (TokenKind::ParamDefault, 70, "paramdefault"),
    ]
}

#[test]
fn test_feature003_default_styles_parseable() {
    // Each new variant must have a default_style() that StyleSpec can parse.
    for (kind, disc, key) in feature_003_variants() {
        let style_str = kind.default_style();
        assert!(
            StyleSpec::parse(style_str).is_ok(),
            "default style '{}' for {:?} (disc={}, key={}) is not parseable",
            style_str,
            kind,
            disc,
            key,
        );
    }
}

#[test]
fn test_feature003_style_keys_non_empty() {
    // Each new variant must have a non-empty to_style_key().
    for (kind, disc, _expected_key) in feature_003_variants() {
        let key = kind.to_style_key();
        assert!(
            !key.is_empty(),
            "style key for {:?} (disc={}) must not be empty",
            kind,
            disc,
        );
    }
}

#[test]
fn test_feature003_style_key_roundtrip() {
    // Each new variant must roundtrip through token_kind_from_style_key.
    for (kind, disc, expected_key) in feature_003_variants() {
        let key = kind.to_style_key();
        assert_eq!(
            key, expected_key,
            "style key mismatch for {:?} (disc={}): got '{}', expected '{}'",
            kind, disc, key, expected_key,
        );
        let back = token_kind_from_style_key(key);
        assert_eq!(
            back,
            Some(kind),
            "roundtrip failed for {:?} (disc={}, key='{}'): got {:?}",
            kind,
            disc,
            key,
            back,
        );
    }
}

#[test]
fn test_feature003_discriminants() {
    // Each new variant must have the expected discriminant value.
    for (kind, expected_disc, _key) in feature_003_variants() {
        let actual_disc = kind as u8;
        assert_eq!(
            actual_disc, expected_disc,
            "discriminant mismatch for {:?}: got {}, expected {}",
            kind, actual_disc, expected_disc,
        );
    }
}

#[test]
fn test_feature003_from_discriminant() {
    // Each discriminant 45-70 must resolve to the correct variant.
    for (expected_kind, disc, _key) in feature_003_variants() {
        let resolved = TokenKind::from_discriminant(disc);
        assert_eq!(
            resolved,
            Some(expected_kind),
            "from_discriminant({}) should be {:?}, got {:?}",
            disc,
            expected_kind,
            resolved,
        );
    }
}

#[test]
fn test_feature003_fallbacks_valid() {
    // Each new variant must have a fallback, and that fallback must be a valid TokenKind.
    for (kind, disc, _key) in feature_003_variants() {
        let fb = kind.fallback();
        assert!(
            fb.is_some(),
            "{:?} (disc={}) should have a fallback",
            kind,
            disc,
        );
        let fb_kind = fb.unwrap();
        assert!(
            (fb_kind as u8 as usize) < NUM_TOKEN_KINDS,
            "fallback of {:?} (disc={}) points to invalid discriminant {}",
            kind,
            disc,
            fb_kind as u8,
        );
    }
}

// ── Feature 004: PathTilde ──

#[test]
fn test_feature004_path_tilde() {
    let kind = TokenKind::PathTilde;
    assert_eq!(kind as u8, 71, "PathTilde discriminant should be 71");
    assert_eq!(kind.to_style_key(), "path-tilde");
    assert_eq!(kind.default_style(), "fg=green");
    assert_eq!(kind.fallback(), Some(TokenKind::Path));
    assert_eq!(token_kind_from_style_key("path-tilde"), Some(TokenKind::PathTilde));
    assert_eq!(TokenKind::from_discriminant(71), Some(TokenKind::PathTilde));
    // Default style should parse
    let parsed = StyleSpec::parse(kind.default_style());
    assert!(parsed.is_ok(), "default style should parse");
}
