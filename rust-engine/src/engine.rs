use std::collections::HashMap;
use std::ffi::CString;

use crate::classifier::{CommandClassifier, CommandClassifierFn, PathCheckerFn};
use crate::parser::Parser;
use crate::style::StyleSpec;
use crate::tokens::{TokenKind, NUM_TOKEN_KINDS};
use crate::HighlightRegion;

/// Persistent engine state. Created once at module load, reused across
/// all highlight calls to avoid allocation in the hot path.
pub struct Engine {
    /// Pre-allocated buffer for highlight regions. Cleared (not freed) between calls.
    pub(crate) region_buf: Vec<HighlightRegion>,
    /// Resolved style for each token kind.
    pub(crate) styles: Vec<StyleSpec>,
    /// Which styles have been explicitly set by the user (vs defaults).
    pub(crate) user_set: Vec<bool>,
    /// Command classifier callback from C.
    pub(crate) classifier: CommandClassifier,
    /// Extension map: file extension (no dot) → pre-formatted null-terminated style string.
    pub(crate) ext_styles: HashMap<Vec<u8>, CString>,
    /// Cached null-terminated style strings for FFI, indexed by TokenKind discriminant.
    pub(crate) style_strs: Vec<CString>,
}

/// Maximum input size (1 MB). Inputs larger than this are skipped.
const MAX_INPUT_SIZE: usize = 1024 * 1024;

fn make_cstring(s: &str) -> CString {
    CString::new(s).unwrap_or_else(|_| CString::new("none").unwrap())
}

impl Engine {
    /// Create a new engine with default styles and the given callbacks.
    pub fn new(classifier_fn: CommandClassifierFn, path_checker_fn: PathCheckerFn) -> Self {
        let classifier = CommandClassifier::new(classifier_fn, path_checker_fn);

        // Initialize styles from defaults
        let mut styles = Vec::with_capacity(NUM_TOKEN_KINDS);
        for i in 0..NUM_TOKEN_KINDS {
            let kind = TokenKind::from_discriminant(i as u8).unwrap_or(TokenKind::Default);
            let spec = StyleSpec::parse(kind.default_style()).unwrap_or_default();
            styles.push(spec);
        }

        let style_strs = styles
            .iter()
            .map(|s| make_cstring(&s.to_region_highlight_string()))
            .collect();

        Engine {
            region_buf: Vec::with_capacity(256),
            styles,
            user_set: vec![false; NUM_TOKEN_KINDS],
            classifier,
            ext_styles: HashMap::new(),
            style_strs,
        }
    }

    /// Highlight a command line buffer. Returns the number of highlight regions produced.
    ///
    /// Results are written to the caller-provided `output` slice.
    /// If the output is too small, returns Err(needed_capacity).
    ///
    /// `cursor_pos` is the byte offset of the cursor for paired-bracket matching.
    /// Pass `u32::MAX` to disable paired-bracket highlighting.
    pub fn highlight(
        &mut self,
        input: &[u8],
        output: &mut [HighlightRegion],
        cursor_pos: u32,
    ) -> Result<usize, usize> {
        self.region_buf.clear();

        // Guard: skip very large inputs
        if input.len() > MAX_INPUT_SIZE {
            return Ok(0);
        }

        // Guard: empty input
        if input.is_empty() {
            return Ok(0);
        }

        // Parse the input and collect highlight regions
        let mut parser = Parser::new(input, &self.classifier);
        parser.parse(&mut self.region_buf);

        // Paired-bracket post-pass: if cursor is at a bracket, restyle both matched regions
        if cursor_pos != u32::MAX {
            for pair in &parser.bracket_pairs {
                let at_open = pair.open_pos == cursor_pos
                    || (cursor_pos > 0 && pair.open_pos == cursor_pos - 1);
                let at_close = pair.close_pos == cursor_pos
                    || (cursor_pos > 0 && pair.close_pos == cursor_pos - 1);
                if at_open || at_close {
                    if pair.open_region_idx < self.region_buf.len() {
                        self.region_buf[pair.open_region_idx].style =
                            crate::tokens::TokenKind::PairedBracket as u8;
                    }
                    if pair.close_region_idx < self.region_buf.len() {
                        self.region_buf[pair.close_region_idx].style =
                            crate::tokens::TokenKind::PairedBracket as u8;
                    }
                    break;
                }
            }
        }

        // Copy to caller's buffer
        let n = self.region_buf.len();
        if n > output.len() {
            return Err(n);
        }
        output[..n].copy_from_slice(&self.region_buf[..n]);
        Ok(n)
    }

    /// Set a custom style for a token kind.
    pub fn set_style(&mut self, token_kind: u8, style_spec: &str) -> Result<(), ()> {
        let idx = token_kind as usize;
        if idx >= NUM_TOKEN_KINDS {
            return Err(());
        }
        let spec = StyleSpec::parse(style_spec)?;
        let cstr = make_cstring(&spec.to_region_highlight_string());
        self.styles[idx] = spec;
        self.user_set[idx] = true;
        self.style_strs[idx] = cstr;
        Ok(())
    }

    /// Load theme from INI content. Applies parsed styles and populates extension map.
    /// INI styles override defaults but are overridden by set_style() calls.
    pub fn load_theme_ini(&mut self, content: &[u8]) {
        let result = crate::theme::parse_ini_content(content);

        // Apply token styles
        for (disc, spec) in result.styles {
            let idx = disc as usize;
            if idx < NUM_TOKEN_KINDS {
                let cstr = make_cstring(&spec.to_region_highlight_string());
                self.styles[idx] = spec;
                self.user_set[idx] = true;
                self.style_strs[idx] = cstr;
            }
        }

        // Merge extension styles (INI overrides LS_COLORS)
        for (ext, style_str) in result.extensions {
            self.ext_styles.insert(ext, make_cstring(&style_str));
        }
    }

    /// Load LS_COLORS extension map. Call BEFORE load_theme_ini() so INI wins.
    pub fn load_lscolors(&mut self, content: &str) {
        let map = crate::theme::parse_lscolors(content);
        for (ext, style_str) in map {
            self.ext_styles.insert(ext, make_cstring(&style_str));
        }
    }

    /// Look up extension style. Returns null-terminated style string or None.
    pub fn resolve_ext_style(&self, ext: &[u8]) -> Option<&std::ffi::CStr> {
        self.ext_styles.get(ext).map(|s| s.as_c_str())
    }

    /// Get the cached style string for a token kind (null-terminated).
    pub fn get_style_cstr(&self, kind: u8) -> &std::ffi::CStr {
        let idx = kind as usize;
        if idx < self.style_strs.len() {
            &self.style_strs[idx]
        } else {
            static NONE: &[u8] = b"none\0";
            unsafe { std::ffi::CStr::from_bytes_with_nul_unchecked(NONE) }
        }
    }

    /// Resolve the effective style for a token kind, walking the fallback chain.
    pub fn resolve_style(&self, kind: TokenKind) -> &StyleSpec {
        let idx = kind as u8 as usize;
        if idx < NUM_TOKEN_KINDS && self.user_set[idx] {
            return &self.styles[idx];
        }
        // Walk fallback chain
        if let Some(fallback) = kind.fallback() {
            let fb_idx = fallback as u8 as usize;
            if fb_idx < NUM_TOKEN_KINDS && self.user_set[fb_idx] {
                return &self.styles[fb_idx];
            }
            // One more level of fallback
            if let Some(fb2) = fallback.fallback() {
                let fb2_idx = fb2 as u8 as usize;
                if fb2_idx < NUM_TOKEN_KINDS && self.user_set[fb2_idx] {
                    return &self.styles[fb2_idx];
                }
            }
        }
        // Return the default style
        if idx < NUM_TOKEN_KINDS {
            &self.styles[idx]
        } else {
            &self.styles[TokenKind::Default as u8 as usize]
        }
    }
}
