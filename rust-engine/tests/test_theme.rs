use zsh_native_syntax::style::{Color, NamedColor};
use zsh_native_syntax::theme;

// === INI section/key → TokenKind mapping tests ===

#[test]
fn test_ini_key_base_section() {
    assert_eq!(theme::ini_key_to_token_kind("base", "default"), Some(18));
    assert_eq!(theme::ini_key_to_token_kind("base", "unknown-token"), Some(0));
    assert_eq!(theme::ini_key_to_token_kind("base", "commandseparator"), Some(8));
    assert_eq!(theme::ini_key_to_token_kind("base", "redirection"), Some(9));
    assert_eq!(theme::ini_key_to_token_kind("base", "comment"), Some(15));
}

#[test]
fn test_ini_key_command_point_section() {
    assert_eq!(theme::ini_key_to_token_kind("command-point", "reserved-word"), Some(7));
    assert_eq!(theme::ini_key_to_token_kind("command-point", "alias"), Some(3));
    assert_eq!(theme::ini_key_to_token_kind("command-point", "suffix-alias"), Some(20));
    assert_eq!(theme::ini_key_to_token_kind("command-point", "global-alias"), Some(21));
    assert_eq!(theme::ini_key_to_token_kind("command-point", "builtin"), Some(2));
    assert_eq!(theme::ini_key_to_token_kind("command-point", "function"), Some(4));
    assert_eq!(theme::ini_key_to_token_kind("command-point", "command"), Some(1));
    assert_eq!(theme::ini_key_to_token_kind("command-point", "precommand"), Some(6));
    assert_eq!(theme::ini_key_to_token_kind("command-point", "hashed-command"), Some(5));
}

#[test]
fn test_ini_key_paths_section() {
    assert_eq!(theme::ini_key_to_token_kind("paths", "path"), Some(17));
    assert_eq!(theme::ini_key_to_token_kind("paths", "pathseparator"), Some(43));
    assert_eq!(theme::ini_key_to_token_kind("paths", "path-to-dir"), Some(44));
    assert_eq!(theme::ini_key_to_token_kind("paths", "globbing"), Some(14));
}

#[test]
fn test_ini_key_arguments_section() {
    assert_eq!(theme::ini_key_to_token_kind("arguments", "single-hyphen-option"), Some(36));
    assert_eq!(theme::ini_key_to_token_kind("arguments", "double-hyphen-option"), Some(37));
    assert_eq!(theme::ini_key_to_token_kind("arguments", "single-quoted-argument"), Some(10));
    assert_eq!(theme::ini_key_to_token_kind("arguments", "double-quoted-argument"), Some(11));
    assert_eq!(theme::ini_key_to_token_kind("arguments", "dollar-quoted-argument"), Some(12));
    assert_eq!(theme::ini_key_to_token_kind("arguments", "back-quoted-argument"), Some(13));
}

#[test]
fn test_ini_key_in_string_section() {
    assert_eq!(theme::ini_key_to_token_kind("in-string", "back-dollar-quoted-argument"), Some(33));
    assert_eq!(
        theme::ini_key_to_token_kind("in-string", "back-or-dollar-double-quoted-argument"),
        Some(31)
    );
}

#[test]
fn test_ini_key_other_section() {
    assert_eq!(theme::ini_key_to_token_kind("other", "assign"), Some(16));
    assert_eq!(theme::ini_key_to_token_kind("other", "history-expansion"), Some(35));
}

// === Feature 003: New INI section tests ===

#[test]
fn test_ini_key_brackets_section() {
    assert_eq!(theme::ini_key_to_token_kind("brackets", "bracket-level-1"), Some(45));
    assert_eq!(theme::ini_key_to_token_kind("brackets", "bracket-level-2"), Some(46));
    assert_eq!(theme::ini_key_to_token_kind("brackets", "bracket-level-3"), Some(47));
    assert_eq!(theme::ini_key_to_token_kind("brackets", "paired-bracket"), Some(48));
}

#[test]
fn test_ini_key_math_section() {
    assert_eq!(theme::ini_key_to_token_kind("math", "mathvar"), Some(56));
    assert_eq!(theme::ini_key_to_token_kind("math", "mathnum"), Some(57));
    assert_eq!(theme::ini_key_to_token_kind("math", "matherr"), Some(58));
}

#[test]
fn test_ini_key_for_loop_section() {
    assert_eq!(theme::ini_key_to_token_kind("for-loop", "forvar"), Some(49));
    assert_eq!(theme::ini_key_to_token_kind("for-loop", "fornum"), Some(50));
    assert_eq!(theme::ini_key_to_token_kind("for-loop", "foroper"), Some(51));
    assert_eq!(theme::ini_key_to_token_kind("for-loop", "forsep"), Some(52));
}

#[test]
fn test_ini_key_case_section() {
    assert_eq!(theme::ini_key_to_token_kind("case", "case-input"), Some(53));
    assert_eq!(theme::ini_key_to_token_kind("case", "case-parentheses"), Some(54));
    assert_eq!(theme::ini_key_to_token_kind("case", "case-condition"), Some(55));
}

#[test]
fn test_ini_key_param_expansion_section() {
    assert_eq!(theme::ini_key_to_token_kind("param-expansion", "paramvar"), Some(68));
    assert_eq!(theme::ini_key_to_token_kind("param-expansion", "paramoper"), Some(69));
    assert_eq!(theme::ini_key_to_token_kind("param-expansion", "paramdefault"), Some(70));
}

// === Feature 003: Extended keys in existing sections ===

#[test]
fn test_ini_key_base_section_extended() {
    assert_eq!(theme::ini_key_to_token_kind("base", "here-string-tri"), Some(59));
    assert_eq!(theme::ini_key_to_token_kind("base", "here-string-text"), Some(60));
    assert_eq!(theme::ini_key_to_token_kind("base", "here-string-var"), Some(61));
    assert_eq!(theme::ini_key_to_token_kind("base", "exec-descriptor"), Some(40));
}

#[test]
fn test_ini_key_command_point_section_extended() {
    assert_eq!(theme::ini_key_to_token_kind("command-point", "single-sq-bracket"), Some(62));
    assert_eq!(theme::ini_key_to_token_kind("command-point", "double-sq-bracket"), Some(63));
    assert_eq!(theme::ini_key_to_token_kind("command-point", "double-paren"), Some(64));
}

#[test]
fn test_ini_key_paths_section_extended() {
    assert_eq!(theme::ini_key_to_token_kind("paths", "globbing-ext"), Some(65));
    assert_eq!(theme::ini_key_to_token_kind("paths", "path-tilde"), Some(71));
}

#[test]
fn test_ini_key_other_section_extended() {
    assert_eq!(theme::ini_key_to_token_kind("other", "variable"), Some(66));
    assert_eq!(theme::ini_key_to_token_kind("other", "assign-array-bracket"), Some(67));
}

#[test]
fn test_ini_key_unknown_keys_ignored() {
    // exec-descriptor now maps to NumericFd (40) — no longer ignored
    assert_eq!(theme::ini_key_to_token_kind("base", "exec-descriptor"), Some(40));
    // F-Sy-H meta-styles are still ignored
    assert_eq!(theme::ini_key_to_token_kind("base", "recursive-base"), None);
    assert_eq!(theme::ini_key_to_token_kind("base", "secondary"), None);
    assert_eq!(theme::ini_key_to_token_kind("nonexistent", "foo"), None);
}

// === INI content parsing tests ===

#[test]
fn test_parse_ini_simple() {
    let ini = b"[base]\ndefault = none\ncomment = black,bold\n";
    let result = theme::parse_ini_content(ini);
    assert!(result.styles.len() >= 2);
}

#[test]
fn test_parse_ini_comments_and_empty_lines() {
    let ini = b"; This is a comment\n\n[base]\n; Another comment\ndefault = none\n\n";
    let result = theme::parse_ini_content(ini);
    assert_eq!(result.styles.len(), 1);
}

#[test]
fn test_parse_ini_unknown_section_ignored() {
    let ini = b"[nonexistent]\nfoo = bar\n[base]\ndefault = none\n";
    let result = theme::parse_ini_content(ini);
    assert_eq!(result.styles.len(), 1); // only [base] default
}

#[test]
fn test_parse_ini_unknown_key_ignored() {
    let ini = b"[base]\nexec-descriptor = fg=red\ndefault = none\n";
    let result = theme::parse_ini_content(ini);
    assert_eq!(result.styles.len(), 2); // both default and exec-descriptor now recognized
}

#[test]
fn test_parse_ini_file_extensions() {
    let ini = b"[file-extensions]\npy = 30,bold\nrs = 73,italic\ntar = 61\n";
    let result = theme::parse_ini_content(ini);
    assert_eq!(result.styles.len(), 0); // no token styles
    assert_eq!(result.extensions.len(), 3);
    assert!(result.extensions.contains_key(b"py" as &[u8]));
    assert!(result.extensions.contains_key(b"rs" as &[u8]));
    assert!(result.extensions.contains_key(b"tar" as &[u8]));
}

#[test]
fn test_parse_ini_extension_style_values() {
    let ini = b"[file-extensions]\npy = 30,bold\n";
    let result = theme::parse_ini_content(ini);
    let py_style = result.extensions.get(b"py" as &[u8]).unwrap();
    assert_eq!(py_style, "fg=30,bold");
}

#[test]
fn test_parse_ini_mixed_sections() {
    let ini = b"[base]\ncomment = 244,bold\n[command-point]\nbuiltin = 63\n[file-extensions]\npy = 30\n";
    let result = theme::parse_ini_content(ini);
    assert_eq!(result.styles.len(), 2); // comment + builtin
    assert_eq!(result.extensions.len(), 1); // py
}

#[test]
fn test_parse_ini_malformed_value_skipped() {
    let ini = b"[base]\ndefault = none\ncomment = !!!invalid!!!\n";
    let result = theme::parse_ini_content(ini);
    // "none" parses fine, "!!!invalid!!!" should fail and be skipped
    assert!(result.styles.len() >= 1);
}

// === SGR parsing tests ===

#[test]
fn test_parse_sgr_bold() {
    let spec = theme::parse_sgr("1").unwrap();
    assert!(spec.bold);
    assert_eq!(spec.fg, None);
}

#[test]
fn test_parse_sgr_fg_standard() {
    let spec = theme::parse_sgr("34").unwrap();
    assert_eq!(spec.fg, Some(Color::Named(NamedColor::Blue)));
}

#[test]
fn test_parse_sgr_fg_256() {
    let spec = theme::parse_sgr("38;5;30").unwrap();
    assert_eq!(spec.fg, Some(Color::Palette(30)));
}

#[test]
fn test_parse_sgr_fg_256_bold() {
    let spec = theme::parse_sgr("38;5;30;1").unwrap();
    assert_eq!(spec.fg, Some(Color::Palette(30)));
    assert!(spec.bold);
}

#[test]
fn test_parse_sgr_truecolor() {
    let spec = theme::parse_sgr("38;2;255;128;0").unwrap();
    assert_eq!(spec.fg, Some(Color::TrueColor(255, 128, 0)));
}

#[test]
fn test_parse_sgr_bg_standard() {
    let spec = theme::parse_sgr("44").unwrap();
    assert_eq!(spec.bg, Some(Color::Named(NamedColor::Blue)));
}

#[test]
fn test_parse_sgr_bg_256() {
    let spec = theme::parse_sgr("48;5;19").unwrap();
    assert_eq!(spec.bg, Some(Color::Palette(19)));
}

#[test]
fn test_parse_sgr_combined() {
    let spec = theme::parse_sgr("01;34").unwrap();
    assert!(spec.bold);
    assert_eq!(spec.fg, Some(Color::Named(NamedColor::Blue)));
}

#[test]
fn test_parse_sgr_italic_underline() {
    let spec = theme::parse_sgr("3;4").unwrap();
    assert!(spec.italic);
    assert!(spec.underline);
}

// === LS_COLORS parsing tests ===

#[test]
fn test_parse_lscolors_basic() {
    let lsc = "*.py=38;5;30;1:*.rs=38;5;73;3:*.tar=38;5;61";
    let map = theme::parse_lscolors(lsc);
    assert_eq!(map.len(), 3);
    assert!(map.contains_key(b"py" as &[u8]));
    assert!(map.contains_key(b"rs" as &[u8]));
    assert!(map.contains_key(b"tar" as &[u8]));
}

#[test]
fn test_parse_lscolors_style_values() {
    let lsc = "*.py=38;5;30;1";
    let map = theme::parse_lscolors(lsc);
    let py = map.get(b"py" as &[u8]).unwrap();
    assert_eq!(py, "fg=30,bold");
}

#[test]
fn test_parse_lscolors_ignores_non_extension() {
    let lsc = "di=01;34:ln=01;36:*.py=38;5;30:fi=00:so=01;35";
    let map = theme::parse_lscolors(lsc);
    assert_eq!(map.len(), 1); // only *.py
    assert!(map.contains_key(b"py" as &[u8]));
}

#[test]
fn test_parse_lscolors_empty() {
    let map = theme::parse_lscolors("");
    assert!(map.is_empty());
}

#[test]
fn test_parse_lscolors_malformed_entry_skipped() {
    let lsc = "*.py=38;5;30:*.bad=xyz:*.rs=38;5;73";
    let map = theme::parse_lscolors(lsc);
    // *.bad=xyz should fail to parse and be skipped
    assert_eq!(map.len(), 2);
}
