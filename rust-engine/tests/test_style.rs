use zsh_native_syntax::style::{Color, NamedColor, StyleSpec};

#[test]
fn test_parse_none() {
    let spec = StyleSpec::parse("none").unwrap();
    assert!(spec.is_none());
}

#[test]
fn test_parse_empty() {
    let spec = StyleSpec::parse("").unwrap();
    assert!(spec.is_none());
}

#[test]
fn test_parse_fg_named() {
    let spec = StyleSpec::parse("fg=green").unwrap();
    assert_eq!(spec.fg, Some(Color::Named(NamedColor::Green)));
    assert_eq!(spec.bg, None);
    assert!(!spec.bold);
}

#[test]
fn test_parse_fg_bold() {
    let spec = StyleSpec::parse("fg=green,bold").unwrap();
    assert_eq!(spec.fg, Some(Color::Named(NamedColor::Green)));
    assert!(spec.bold);
    assert!(!spec.underline);
}

#[test]
fn test_parse_fg_red_bold() {
    let spec = StyleSpec::parse("fg=red,bold").unwrap();
    assert_eq!(spec.fg, Some(Color::Named(NamedColor::Red)));
    assert!(spec.bold);
}

#[test]
fn test_parse_underline() {
    let spec = StyleSpec::parse("underline").unwrap();
    assert!(spec.underline);
    assert_eq!(spec.fg, None);
}

#[test]
fn test_parse_fg_bg_underline() {
    let spec = StyleSpec::parse("fg=#00cc00,bg=black,underline").unwrap();
    assert_eq!(spec.fg, Some(Color::TrueColor(0x00, 0xcc, 0x00)));
    assert_eq!(spec.bg, Some(Color::Named(NamedColor::Black)));
    assert!(spec.underline);
    assert!(!spec.bold);
}

#[test]
fn test_parse_palette_color() {
    let spec = StyleSpec::parse("fg=196").unwrap();
    assert_eq!(spec.fg, Some(Color::Palette(196)));
}

#[test]
fn test_parse_default_color() {
    let spec = StyleSpec::parse("fg=default").unwrap();
    assert_eq!(spec.fg, Some(Color::Default));
}

#[test]
fn test_parse_all_attributes() {
    let spec = StyleSpec::parse("fg=cyan,bold,underline,italic,standout,strikethrough").unwrap();
    assert_eq!(spec.fg, Some(Color::Named(NamedColor::Cyan)));
    assert!(spec.bold);
    assert!(spec.underline);
    assert!(spec.italic);
    assert!(spec.standout);
    assert!(spec.strikethrough);
}

#[test]
fn test_parse_invalid() {
    assert!(StyleSpec::parse("fg=notacolor").is_err());
    assert!(StyleSpec::parse("invalid_attr").is_err());
}

#[test]
fn test_roundtrip_simple() {
    let spec = StyleSpec::parse("fg=green,bold").unwrap();
    let s = spec.to_region_highlight_string();
    assert_eq!(s, "fg=green,bold");
}

#[test]
fn test_roundtrip_none() {
    let spec = StyleSpec::parse("none").unwrap();
    let s = spec.to_region_highlight_string();
    assert_eq!(s, "none");
}

#[test]
fn test_roundtrip_truecolor() {
    let spec = StyleSpec::parse("fg=#aabbcc,bg=red").unwrap();
    let s = spec.to_region_highlight_string();
    assert_eq!(s, "fg=#aabbcc,bg=red");
}

#[test]
fn test_roundtrip_palette() {
    let spec = StyleSpec::parse("fg=196,bg=236").unwrap();
    let s = spec.to_region_highlight_string();
    assert_eq!(s, "fg=196,bg=236");
}

#[test]
fn test_parse_whitespace_tolerant() {
    let spec = StyleSpec::parse("  fg=green , bold  ").unwrap();
    assert_eq!(spec.fg, Some(Color::Named(NamedColor::Green)));
    assert!(spec.bold);
}

#[test]
fn test_all_named_colors() {
    for color in &[
        "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    ] {
        let s = format!("fg={}", color);
        assert!(StyleSpec::parse(&s).is_ok(), "failed to parse fg={}", color);
    }
}

// === F-Sy-H shorthand format tests ===

#[test]
fn test_shorthand_none() {
    let spec = StyleSpec::parse_shorthand("none").unwrap();
    assert!(spec.is_none());
}

#[test]
fn test_shorthand_bare_number() {
    let spec = StyleSpec::parse_shorthand("63").unwrap();
    assert_eq!(spec.fg, Some(Color::Palette(63)));
    assert_eq!(spec.bg, None);
    assert!(!spec.bold);
}

#[test]
fn test_shorthand_bare_color_name() {
    let spec = StyleSpec::parse_shorthand("blue").unwrap();
    assert_eq!(spec.fg, Some(Color::Named(NamedColor::Blue)));
}

#[test]
fn test_shorthand_number_bold() {
    let spec = StyleSpec::parse_shorthand("63,bold").unwrap();
    assert_eq!(spec.fg, Some(Color::Palette(63)));
    assert!(spec.bold);
}

#[test]
fn test_shorthand_bg_prefix() {
    let spec = StyleSpec::parse_shorthand("bg:19").unwrap();
    assert_eq!(spec.fg, None);
    assert_eq!(spec.bg, Some(Color::Palette(19)));
}

#[test]
fn test_shorthand_fg_and_bg() {
    let spec = StyleSpec::parse_shorthand("177,bg:19").unwrap();
    assert_eq!(spec.fg, Some(Color::Palette(177)));
    assert_eq!(spec.bg, Some(Color::Palette(19)));
}

#[test]
fn test_shorthand_multiple_attributes() {
    let spec = StyleSpec::parse_shorthand("24,bold,italic").unwrap();
    assert_eq!(spec.fg, Some(Color::Palette(24)));
    assert!(spec.bold);
    assert!(spec.italic);
}

#[test]
fn test_shorthand_named_color_bold() {
    let spec = StyleSpec::parse_shorthand("black,bold").unwrap();
    assert_eq!(spec.fg, Some(Color::Named(NamedColor::Black)));
    assert!(spec.bold);
}

#[test]
fn test_shorthand_truecolor() {
    let spec = StyleSpec::parse_shorthand("#1e88e5").unwrap();
    assert_eq!(spec.fg, Some(Color::TrueColor(0x1e, 0x88, 0xe5)));
}

#[test]
fn test_shorthand_underline_only() {
    let spec = StyleSpec::parse_shorthand("underline").unwrap();
    assert!(spec.underline);
    assert_eq!(spec.fg, None);
}

#[test]
fn test_shorthand_number_underline() {
    let spec = StyleSpec::parse_shorthand("248,underline").unwrap();
    assert_eq!(spec.fg, Some(Color::Palette(248)));
    assert!(spec.underline);
}

#[test]
fn test_shorthand_falls_back_to_standard() {
    // Standard fg=/bg= format should also work via shorthand parser
    let spec = StyleSpec::parse_shorthand("fg=green,bold").unwrap();
    assert_eq!(spec.fg, Some(Color::Named(NamedColor::Green)));
    assert!(spec.bold);
}

#[test]
fn test_shorthand_roundtrip() {
    let spec = StyleSpec::parse_shorthand("63,bold").unwrap();
    assert_eq!(spec.to_region_highlight_string(), "fg=63,bold");
}

#[test]
fn test_shorthand_empty() {
    let spec = StyleSpec::parse_shorthand("").unwrap();
    assert!(spec.is_none());
}

#[test]
fn test_shorthand_bg_named_color() {
    let spec = StyleSpec::parse_shorthand("bg:blue").unwrap();
    assert_eq!(spec.bg, Some(Color::Named(NamedColor::Blue)));
    assert_eq!(spec.fg, None);
}
