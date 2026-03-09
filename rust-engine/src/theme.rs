//! INI theme parser and LS_COLORS integration.
//!
//! Handles parsing of F-Sy-H INI theme files and LS_COLORS environment
//! variable to populate the engine's style and extension maps.

use std::collections::HashMap;

use crate::style::StyleSpec;
use crate::tokens::TokenKind;

/// Map an INI section name + key name to a TokenKind discriminant.
/// Returns None for unknown/ignored keys (silently skipped).
pub fn ini_key_to_token_kind(section: &str, key: &str) -> Option<u8> {
    match (section, key) {
        // [base]
        ("base", "default") => Some(TokenKind::Default as u8),
        ("base", "unknown-token") => Some(TokenKind::Unknown as u8),
        ("base", "commandseparator") => Some(TokenKind::CommandSeparator as u8),
        ("base", "redirection") => Some(TokenKind::Redirection as u8),
        ("base", "comment") => Some(TokenKind::Comment as u8),
        // [command-point]
        ("command-point", "reserved-word") => Some(TokenKind::ReservedWord as u8),
        ("command-point", "alias") => Some(TokenKind::Alias as u8),
        ("command-point", "suffix-alias") => Some(TokenKind::SuffixAlias as u8),
        ("command-point", "global-alias") => Some(TokenKind::GlobalAlias as u8),
        ("command-point", "builtin") => Some(TokenKind::Builtin as u8),
        ("command-point", "function") => Some(TokenKind::Function as u8),
        ("command-point", "command") => Some(TokenKind::Command as u8),
        ("command-point", "precommand") => Some(TokenKind::Precommand as u8),
        ("command-point", "hashed-command") => Some(TokenKind::HashedCommand as u8),
        // [paths]
        ("paths", "path") => Some(TokenKind::Path as u8),
        ("paths", "pathseparator") => Some(TokenKind::PathSeparator as u8),
        ("paths", "path-to-dir") => Some(TokenKind::PathToDir as u8),
        ("paths", "globbing") => Some(TokenKind::Globbing as u8),
        // [arguments]
        ("arguments", "single-hyphen-option") => Some(TokenKind::SingleHyphenOption as u8),
        ("arguments", "double-hyphen-option") => Some(TokenKind::DoubleHyphenOption as u8),
        ("arguments", "back-quoted-argument") => Some(TokenKind::BackQuoted as u8),
        ("arguments", "single-quoted-argument") => Some(TokenKind::SingleQuoted as u8),
        ("arguments", "double-quoted-argument") => Some(TokenKind::DoubleQuoted as u8),
        ("arguments", "dollar-quoted-argument") => Some(TokenKind::DollarQuoted as u8),
        // [in-string]
        ("in-string", "back-dollar-quoted-argument") => Some(TokenKind::BackDollarQuoted as u8),
        ("in-string", "back-or-dollar-double-quoted-argument") => {
            Some(TokenKind::DollarDoubleQuoted as u8)
        }
        // [other]
        ("other", "assign") => Some(TokenKind::Assign as u8),
        ("other", "history-expansion") => Some(TokenKind::HistoryExpansion as u8),
        ("other", "variable") => Some(TokenKind::Variable as u8),
        ("other", "assign-array-bracket") => Some(TokenKind::AssignArrayBracket as u8),
        // [base] extended keys
        ("base", "here-string-tri") => Some(TokenKind::HereStringTri as u8),
        ("base", "here-string-text") => Some(TokenKind::HereStringText as u8),
        ("base", "here-string-var") => Some(TokenKind::HereStringVar as u8),
        ("base", "exec-descriptor") => Some(TokenKind::NumericFd as u8),
        // [command-point] extended keys
        ("command-point", "single-sq-bracket") => Some(TokenKind::SingleSqBracket as u8),
        ("command-point", "double-sq-bracket") => Some(TokenKind::DoubleSqBracket as u8),
        ("command-point", "double-paren") => Some(TokenKind::DoubleParen as u8),
        // [paths] extended keys
        ("paths", "globbing-ext") => Some(TokenKind::GlobbingExt as u8),
        ("paths", "path-tilde") => Some(TokenKind::PathTilde as u8),
        // [brackets]
        ("brackets", "bracket-level-1") => Some(TokenKind::BracketLevel1 as u8),
        ("brackets", "bracket-level-2") => Some(TokenKind::BracketLevel2 as u8),
        ("brackets", "bracket-level-3") => Some(TokenKind::BracketLevel3 as u8),
        ("brackets", "paired-bracket") => Some(TokenKind::PairedBracket as u8),
        // [math]
        ("math", "mathvar") => Some(TokenKind::MathVar as u8),
        ("math", "mathnum") => Some(TokenKind::MathNum as u8),
        ("math", "matherr") => Some(TokenKind::MathErr as u8),
        // [for-loop]
        ("for-loop", "forvar") => Some(TokenKind::ForVar as u8),
        ("for-loop", "fornum") => Some(TokenKind::ForNum as u8),
        ("for-loop", "foroper") => Some(TokenKind::ForOper as u8),
        ("for-loop", "forsep") => Some(TokenKind::ForSep as u8),
        // [case]
        ("case", "case-input") => Some(TokenKind::CaseInput as u8),
        ("case", "case-parentheses") => Some(TokenKind::CaseParentheses as u8),
        ("case", "case-condition") => Some(TokenKind::CaseCondition as u8),
        // [param-expansion]
        ("param-expansion", "paramvar") => Some(TokenKind::ParamVar as u8),
        ("param-expansion", "paramoper") => Some(TokenKind::ParamOper as u8),
        ("param-expansion", "paramdefault") => Some(TokenKind::ParamDefault as u8),
        // Ignored keys/sections (F-Sy-H meta-styles, secondary, etc.)
        _ => None,
    }
}

/// Result of parsing an INI theme file.
pub struct IniThemeResult {
    /// Token styles: (discriminant, parsed StyleSpec)
    pub styles: Vec<(u8, StyleSpec)>,
    /// Extension styles: extension (no dot) → pre-formatted style string
    pub extensions: HashMap<Vec<u8>, String>,
}

/// Parse INI theme content into styles and extension map.
pub fn parse_ini_content(content: &[u8]) -> IniThemeResult {
    let mut styles = Vec::new();
    let mut extensions: HashMap<Vec<u8>, String> = HashMap::new();
    let mut current_section = "";

    let text = match std::str::from_utf8(content) {
        Ok(t) => t,
        Err(_) => return IniThemeResult { styles, extensions },
    };

    for line in text.lines() {
        let line = line.trim();

        // Skip empty lines and comments
        if line.is_empty() || line.starts_with(';') {
            continue;
        }

        // Section header
        if line.starts_with('[') {
            if let Some(end) = line.find(']') {
                current_section = &line[1..end];
            }
            continue;
        }

        // Key = value
        if let Some(eq_pos) = line.find('=') {
            let key = line[..eq_pos].trim();
            let value = line[eq_pos + 1..].trim();

            if current_section == "file-extensions" {
                // File extension entry
                if let Ok(spec) = StyleSpec::parse_shorthand(value) {
                    let style_str = spec.to_region_highlight_string();
                    extensions.insert(key.as_bytes().to_vec(), style_str);
                }
            } else if let Some(disc) = ini_key_to_token_kind(current_section, key) {
                if let Ok(spec) = StyleSpec::parse_shorthand(value) {
                    styles.push((disc, spec));
                }
            }
            // Unknown keys/sections are silently ignored
        }
    }

    IniThemeResult { styles, extensions }
}

/// Parse an SGR (Select Graphic Rendition) code string into a StyleSpec.
/// SGR codes are semicolon-separated numbers like "38;5;30;1" or "01;34".
pub fn parse_sgr(sgr: &str) -> Result<StyleSpec, ()> {
    let mut spec = StyleSpec::default();
    let parts: Vec<&str> = sgr.split(';').collect();
    let mut i = 0;

    while i < parts.len() {
        let code: u32 = parts[i].parse().map_err(|_| ())?;
        match code {
            0 => {
                spec = StyleSpec::default();
            }
            1 => spec.bold = true,
            3 => spec.italic = true,
            4 => spec.underline = true,
            7 => spec.standout = true,
            9 => spec.strikethrough = true,
            30..=37 => {
                use crate::style::{Color, NamedColor};
                let named = match code {
                    30 => NamedColor::Black,
                    31 => NamedColor::Red,
                    32 => NamedColor::Green,
                    33 => NamedColor::Yellow,
                    34 => NamedColor::Blue,
                    35 => NamedColor::Magenta,
                    36 => NamedColor::Cyan,
                    37 => NamedColor::White,
                    _ => unreachable!(),
                };
                spec.fg = Some(Color::Named(named));
            }
            38 => {
                // Extended foreground
                if i + 1 < parts.len() {
                    let sub: u32 = parts[i + 1].parse().map_err(|_| ())?;
                    if sub == 5 && i + 2 < parts.len() {
                        // 256-color: 38;5;N
                        let n: u8 = parts[i + 2].parse().map_err(|_| ())?;
                        spec.fg = Some(crate::style::Color::Palette(n));
                        i += 2;
                    } else if sub == 2 && i + 4 < parts.len() {
                        // True color: 38;2;R;G;B
                        let r: u8 = parts[i + 2].parse().map_err(|_| ())?;
                        let g: u8 = parts[i + 3].parse().map_err(|_| ())?;
                        let b: u8 = parts[i + 4].parse().map_err(|_| ())?;
                        spec.fg = Some(crate::style::Color::TrueColor(r, g, b));
                        i += 4;
                    }
                }
            }
            40..=47 => {
                use crate::style::{Color, NamedColor};
                let named = match code {
                    40 => NamedColor::Black,
                    41 => NamedColor::Red,
                    42 => NamedColor::Green,
                    43 => NamedColor::Yellow,
                    44 => NamedColor::Blue,
                    45 => NamedColor::Magenta,
                    46 => NamedColor::Cyan,
                    47 => NamedColor::White,
                    _ => unreachable!(),
                };
                spec.bg = Some(Color::Named(named));
            }
            48 => {
                // Extended background
                if i + 1 < parts.len() {
                    let sub: u32 = parts[i + 1].parse().map_err(|_| ())?;
                    if sub == 5 && i + 2 < parts.len() {
                        // 256-color bg: 48;5;N
                        let n: u8 = parts[i + 2].parse().map_err(|_| ())?;
                        spec.bg = Some(crate::style::Color::Palette(n));
                        i += 2;
                    } else if sub == 2 && i + 4 < parts.len() {
                        // True color bg: 48;2;R;G;B
                        let r: u8 = parts[i + 2].parse().map_err(|_| ())?;
                        let g: u8 = parts[i + 3].parse().map_err(|_| ())?;
                        let b: u8 = parts[i + 4].parse().map_err(|_| ())?;
                        spec.bg = Some(crate::style::Color::TrueColor(r, g, b));
                        i += 4;
                    }
                }
            }
            _ => {
                // Unknown SGR code — skip
            }
        }
        i += 1;
    }

    Ok(spec)
}

/// Parse LS_COLORS string into an extension map.
/// Only processes `*.ext=SGR` entries; ignores `di=`, `ln=`, etc.
pub fn parse_lscolors(content: &str) -> HashMap<Vec<u8>, String> {
    let mut map = HashMap::new();

    for entry in content.split(':') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }

        // Only process *.ext= entries
        if let Some(rest) = entry.strip_prefix("*.") {
            if let Some(eq_pos) = rest.find('=') {
                let ext = &rest[..eq_pos];
                let sgr = &rest[eq_pos + 1..];

                if let Ok(spec) = parse_sgr(sgr) {
                    let style_str = spec.to_region_highlight_string();
                    map.insert(ext.as_bytes().to_vec(), style_str);
                }
            }
        }
    }

    map
}
