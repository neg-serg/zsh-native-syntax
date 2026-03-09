use crate::classifier::{CommandClassifier, CommandType};
use crate::scanner::{is_word_break, CharClass, Scanner, CHAR_CLASS};
use crate::tokens::TokenKind;
use crate::HighlightRegion;

/// Maximum recursion depth for nested constructs (command substitution, etc.)
const MAX_DEPTH: u32 = 32;

/// Parser state
pub struct Parser<'a> {
    scanner: Scanner<'a>,
    classifier: &'a CommandClassifier,
    /// True when the next word should be classified as a command.
    expecting_command: bool,
    /// Current recursion depth.
    depth: u32,
    /// Set after `for`/`case`/`select` to expect `in` as a keyword.
    expect_in_keyword: bool,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a [u8], classifier: &'a CommandClassifier) -> Self {
        Parser {
            scanner: Scanner::new(input),
            classifier,
            expecting_command: true,
            depth: 0,
            expect_in_keyword: false,
        }
    }

    /// Create a sub-parser for recursive parsing (e.g., inside command substitution).
    fn sub_parser(input: &'a [u8], classifier: &'a CommandClassifier, depth: u32) -> Self {
        Parser {
            scanner: Scanner::new(input),
            classifier,
            expecting_command: true,
            depth,
            expect_in_keyword: false,
        }
    }

    /// Parse the entire input and append highlight regions to `out`.
    pub fn parse(&mut self, out: &mut Vec<HighlightRegion>) {
        while !self.scanner.is_at_end() {
            self.scanner.skip_whitespace();
            if self.scanner.is_at_end() {
                break;
            }

            let b = self.scanner.peek().unwrap();
            let class = CHAR_CLASS[b as usize];

            match class {
                // Operators / separators
                CharClass::Pipe => self.scan_pipe(out),
                CharClass::Amp => self.scan_amp(out),
                CharClass::Semi => self.scan_semi(out),
                CharClass::Newline => {
                    self.scanner.advance();
                    self.expecting_command = true;
                }

                // Redirections
                CharClass::Less => self.scan_redirection(out),
                CharClass::Greater => self.scan_redirection(out),

                // Quoting
                CharClass::SingleQuote => self.scan_single_quote(out),
                CharClass::DoubleQuote => self.scan_double_quote(out),

                // Dollar (expansion or dollar-quote)
                CharClass::Dollar => self.scan_dollar(out),

                // Backtick
                CharClass::Backtick => self.scan_backtick(out),

                // Comment — # at word-initial position is always a comment
                // (in interactive mode INTERACTIVE_COMMENTS is set)
                CharClass::Hash => self.scan_comment(out),

                // Parentheses
                CharClass::ParenOpen => {
                    let start = self.scanner.pos();
                    self.scanner.advance();
                    out.push(HighlightRegion {
                        start: start as u32,
                        end: self.scanner.pos() as u32,
                        style: TokenKind::Default as u8,
                    });
                    self.expecting_command = true;
                }
                CharClass::ParenClose => {
                    let start = self.scanner.pos();
                    self.scanner.advance();
                    out.push(HighlightRegion {
                        start: start as u32,
                        end: self.scanner.pos() as u32,
                        style: TokenKind::Default as u8,
                    });
                }

                // History expansion: !! !word !-n !$ !* !# !?str?
                CharClass::Bang => {
                    match self.scanner.peek_ahead(1) {
                        Some(b'!') | Some(b'-') | Some(b'$') | Some(b'*')
                        | Some(b'#') | Some(b'?') | Some(b'{')
                        | Some(b'0'..=b'9') | Some(b'a'..=b'z')
                        | Some(b'A'..=b'Z') | Some(b'_') => {
                            self.scan_history_expansion(out);
                        }
                        // Standalone ! → reserved word (negation)
                        _ => self.scan_word(out),
                    }
                }

                // ^old^new^ — quick history substitution (command position only)
                CharClass::Caret => {
                    if self.expecting_command {
                        self.scan_caret_substitution(out);
                    } else {
                        self.scan_word(out);
                    }
                }

                // Everything else — a word
                _ => self.scan_word(out),
            }
        }
    }

    /// Scan a word token (command or argument).
    fn scan_word(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        let mut has_glob = false;
        let mut has_equals = false;
        let mut equals_pos = 0;

        // Scan the word — consume until word break
        while let Some(b) = self.scanner.peek() {
            if is_word_break(b) {
                break;
            }
            match CHAR_CLASS[b as usize] {
                CharClass::SingleQuote => {
                    // Inline quoted section within a word
                    self.scanner.advance(); // skip opening '
                    while let Some(qb) = self.scanner.peek() {
                        self.scanner.advance();
                        if qb == b'\'' {
                            break;
                        }
                    }
                    continue;
                }
                CharClass::DoubleQuote => {
                    self.scanner.advance(); // skip opening "
                    while let Some(qb) = self.scanner.peek() {
                        self.scanner.advance();
                        if qb == b'"' {
                            break;
                        }
                        if qb == b'\\' {
                            self.scanner.advance(); // skip escaped char
                        }
                    }
                    continue;
                }
                CharClass::Backslash => {
                    self.scanner.advance(); // skip backslash
                    self.scanner.advance(); // skip next char
                    continue;
                }
                CharClass::Dollar | CharClass::Backtick => {
                    // End the word here — dollar/backtick will be handled separately
                    break;
                }
                CharClass::Star | CharClass::Question | CharClass::BracketOpen => {
                    has_glob = true;
                }
                CharClass::Equals if !has_equals => {
                    has_equals = true;
                    equals_pos = self.scanner.pos() - start;
                }
                _ => {}
            }
            self.scanner.advance();
        }

        let end = self.scanner.pos();
        if end <= start {
            return;
        }

        // Get the word bytes for classification.
        // remaining() starts at `end`, so we need to reach back.
        let word = unsafe {
            std::slice::from_raw_parts(
                self.scanner.remaining().as_ptr().sub(end - start),
                end - start,
            )
        };

        let kind = self.classify_word(word, has_glob, has_equals, equals_pos);

        // For path tokens, emit sub-regions for path separators
        if matches!(kind, TokenKind::Path | TokenKind::PathToDir) {
            emit_path_subregions(word, start, kind, out);
        } else {
            out.push(HighlightRegion {
                start: start as u32,
                end: end as u32,
                style: kind as u8,
            });
        }

        // Update parser state based on what we just classified
        match kind {
            TokenKind::CommandSeparator => {
                self.expecting_command = true;
            }
            TokenKind::ReservedWord => {
                // After certain reserved words, the next word is still command-like
                if word == b"do" || word == b"then" || word == b"else" || word == b"elif"
                    || word == b"{" || word == b"!"
                {
                    self.expecting_command = true;
                } else if word == b"for" || word == b"case" || word == b"select" {
                    self.expecting_command = false;
                    self.expect_in_keyword = true;
                } else {
                    self.expecting_command = false;
                }
            }
            TokenKind::Precommand => {
                // After precommand, next word is still a command
                self.expecting_command = true;
            }
            _ => {
                if self.expecting_command {
                    self.expecting_command = false;
                    self.expect_in_keyword = false;
                }
            }
        }
    }

    /// Classify a word token based on parser state and command lookup.
    fn classify_word(
        &mut self,
        word: &[u8],
        has_glob: bool,
        has_equals: bool,
        equals_pos: usize,
    ) -> TokenKind {
        // Check `in` after for/case/select — `in` appears in argument position
        if self.expect_in_keyword && word == b"in" {
            self.expect_in_keyword = false;
            return TokenKind::ReservedWord;
        }

        // Assignment: VAR=value (equals not at position 0, left side is valid identifier)
        if has_equals && equals_pos > 0 && self.expecting_command {
            let left = &word[..equals_pos];
            if is_valid_identifier(left) {
                return TokenKind::Assign;
            }
        }

        if self.expecting_command {

            // Classify via C callback
            let cmd_type = self.classifier.classify_command(word);
            match cmd_type {
                CommandType::Builtin => TokenKind::Builtin,
                CommandType::External => TokenKind::Command,
                CommandType::Function => TokenKind::Function,
                CommandType::Alias => TokenKind::Alias,
                CommandType::Reserved => TokenKind::ReservedWord,
                CommandType::Precommand => TokenKind::Precommand,
                CommandType::Hashed => TokenKind::HashedCommand,
                CommandType::Unknown => TokenKind::Unknown,
            }
        } else {
            // Argument position
            if has_glob {
                return TokenKind::Globbing;
            }

            // Check for options
            if word.len() >= 2 && word[0] == b'-' {
                if word[1] == b'-' {
                    return TokenKind::DoubleHyphenOption;
                }
                return TokenKind::SingleHyphenOption;
            }

            // Check for path
            if looks_like_path(word) {
                let path_type = self.classifier.path_type(word);
                if path_type == 2 {
                    return TokenKind::PathToDir;
                } else if path_type == 1 {
                    return TokenKind::Path;
                }
            }

            TokenKind::Default
        }
    }

    // ─── Operator scanning ───

    fn scan_pipe(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        self.scanner.advance(); // consume |

        if self.scanner.peek() == Some(b'|') {
            self.scanner.advance(); // ||
        } else if self.scanner.peek() == Some(b'&') {
            self.scanner.advance(); // |&
        }

        out.push(HighlightRegion {
            start: start as u32,
            end: self.scanner.pos() as u32,
            style: TokenKind::CommandSeparator as u8,
        });
        self.expecting_command = true;
    }

    fn scan_amp(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        self.scanner.advance(); // consume &

        if self.scanner.peek() == Some(b'&') {
            self.scanner.advance(); // &&
        }

        out.push(HighlightRegion {
            start: start as u32,
            end: self.scanner.pos() as u32,
            style: TokenKind::CommandSeparator as u8,
        });
        self.expecting_command = true;
    }

    fn scan_semi(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        self.scanner.advance(); // consume ;

        // ;; for case patterns
        if self.scanner.peek() == Some(b';') {
            self.scanner.advance();
        }

        out.push(HighlightRegion {
            start: start as u32,
            end: self.scanner.pos() as u32,
            style: TokenKind::CommandSeparator as u8,
        });
        self.expecting_command = true;
    }

    fn scan_redirection(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();

        // Check for fd number before the operator (e.g., 2> or 2>&1)
        // We need to look back, but since we process left-to-right, the fd is
        // typically part of the previous word. For now, just handle the operator.

        let b = self.scanner.peek().unwrap();
        self.scanner.advance();

        // Handle >> or >| or >& or << or <<< or <& etc.
        if let Some(next) = self.scanner.peek() {
            match (b, next) {
                (b'>', b'>') | (b'>', b'|') | (b'>', b'&') | (b'<', b'<') | (b'<', b'&')
                | (b'<', b'>') => {
                    self.scanner.advance();
                    // <<< (here-string)
                    if b == b'<' && next == b'<' && self.scanner.peek() == Some(b'<') {
                        self.scanner.advance();
                    }
                }
                _ => {}
            }
        }

        // After >& check for fd number like >&2
        if self.scanner.peek().map_or(false, |b| b.is_ascii_digit()) {
            // Consume the fd number
            while self.scanner.peek().map_or(false, |b| b.is_ascii_digit()) {
                self.scanner.advance();
            }
        }

        out.push(HighlightRegion {
            start: start as u32,
            end: self.scanner.pos() as u32,
            style: TokenKind::Redirection as u8,
        });
        // After redirection, next word is a filename (argument), not a command
        // But after pipe, next word IS a command — redirections don't reset command state
    }

    // ─── Quoting ───

    fn scan_single_quote(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        self.scanner.advance(); // skip opening '

        let mut closed = false;
        while let Some(b) = self.scanner.peek() {
            self.scanner.advance();
            if b == b'\'' {
                closed = true;
                break;
            }
        }

        let kind = if closed {
            TokenKind::SingleQuoted
        } else {
            TokenKind::SingleQuotedUnclosed
        };

        out.push(HighlightRegion {
            start: start as u32,
            end: self.scanner.pos() as u32,
            style: kind as u8,
        });

        if self.expecting_command {
            self.expecting_command = false;
        }
    }

    fn scan_double_quote(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        self.scanner.advance(); // skip opening "

        let mut closed = false;
        while let Some(b) = self.scanner.peek() {
            match b {
                b'"' => {
                    self.scanner.advance();
                    closed = true;
                    break;
                }
                b'\\' => {
                    // Escape sequence inside double quote
                    self.scanner.advance(); // skip backslash
                    self.scanner.advance(); // skip escaped char
                }
                b'$' => {
                    // Could be expansion inside double quote — handle inline
                    // For now, just consume it as part of the string
                    self.scanner.advance();
                    // Consume variable name if present
                    if self.scanner.peek() == Some(b'{') {
                        self.scanner.advance();
                        let mut brace_depth = 1;
                        while !self.scanner.is_at_end() && brace_depth > 0 {
                            match self.scanner.peek() {
                                Some(b'{') => {
                                    brace_depth += 1;
                                    self.scanner.advance();
                                }
                                Some(b'}') => {
                                    brace_depth -= 1;
                                    self.scanner.advance();
                                }
                                _ => {
                                    self.scanner.advance();
                                }
                            }
                        }
                    } else if self.scanner.peek() == Some(b'(') {
                        self.scanner.advance();
                        // Check for $(( — arithmetic
                        if self.scanner.peek() == Some(b'(') {
                            self.scanner.advance();
                            let mut paren_depth = 2;
                            while !self.scanner.is_at_end() && paren_depth > 0 {
                                match self.scanner.peek() {
                                    Some(b'(') => {
                                        paren_depth += 1;
                                        self.scanner.advance();
                                    }
                                    Some(b')') => {
                                        paren_depth -= 1;
                                        self.scanner.advance();
                                    }
                                    _ => {
                                        self.scanner.advance();
                                    }
                                }
                            }
                        } else {
                            // $( — command substitution
                            let mut paren_depth = 1;
                            while !self.scanner.is_at_end() && paren_depth > 0 {
                                match self.scanner.peek() {
                                    Some(b'(') => {
                                        paren_depth += 1;
                                        self.scanner.advance();
                                    }
                                    Some(b')') => {
                                        paren_depth -= 1;
                                        self.scanner.advance();
                                    }
                                    _ => {
                                        self.scanner.advance();
                                    }
                                }
                            }
                        }
                    } else {
                        // Simple $VAR
                        while self
                            .scanner
                            .peek()
                            .map_or(false, |b| b.is_ascii_alphanumeric() || b == b'_')
                        {
                            self.scanner.advance();
                        }
                    }
                }
                b'`' => {
                    // Backtick inside double quote
                    self.scanner.advance();
                    while let Some(qb) = self.scanner.peek() {
                        self.scanner.advance();
                        if qb == b'`' {
                            break;
                        }
                        if qb == b'\\' {
                            self.scanner.advance();
                        }
                    }
                }
                _ => {
                    self.scanner.advance();
                }
            }
        }

        let kind = if closed {
            TokenKind::DoubleQuoted
        } else {
            TokenKind::DoubleQuotedUnclosed
        };

        out.push(HighlightRegion {
            start: start as u32,
            end: self.scanner.pos() as u32,
            style: kind as u8,
        });

        if self.expecting_command {
            self.expecting_command = false;
        }
    }

    // ─── Dollar ───

    fn scan_dollar(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        self.scanner.advance(); // skip $

        match self.scanner.peek() {
            Some(b'\'') => {
                // $'...' — dollar-quoted string
                self.scanner.advance(); // skip '
                let mut closed = false;
                while let Some(b) = self.scanner.peek() {
                    self.scanner.advance();
                    if b == b'\'' {
                        closed = true;
                        break;
                    }
                    if b == b'\\' {
                        self.scanner.advance(); // skip escaped char
                    }
                }
                let kind = if closed {
                    TokenKind::DollarQuoted
                } else {
                    TokenKind::DollarQuotedUnclosed
                };
                out.push(HighlightRegion {
                    start: start as u32,
                    end: self.scanner.pos() as u32,
                    style: kind as u8,
                });
                if self.expecting_command {
                    self.expecting_command = false;
                }
            }
            Some(b'(') => {
                self.scanner.advance(); // skip (
                if self.scanner.peek() == Some(b'(') {
                    // $(( — arithmetic expansion
                    self.scanner.advance(); // skip second (
                    let delim_end = self.scanner.pos();
                    out.push(HighlightRegion {
                        start: start as u32,
                        end: delim_end as u32,
                        style: TokenKind::ArithmeticExpansion as u8,
                    });
                    // Consume until ))
                    let mut depth: u32 = 2;
                    while !self.scanner.is_at_end() && depth > 0 {
                        match self.scanner.peek() {
                            Some(b'(') => {
                                depth += 1;
                                self.scanner.advance();
                            }
                            Some(b')') => {
                                depth -= 1;
                                self.scanner.advance();
                            }
                            _ => {
                                self.scanner.advance();
                            }
                        }
                    }
                    // The entire $((..)) is one arithmetic token
                    // Overwrite with single region covering everything
                    let last = out.last_mut().unwrap();
                    last.end = self.scanner.pos() as u32;
                } else {
                    // $( — command substitution
                    let delim_end = self.scanner.pos();
                    out.push(HighlightRegion {
                        start: start as u32,
                        end: delim_end as u32,
                        style: TokenKind::CommandSubstitutionDelimiter as u8,
                    });

                    // Parse inner content recursively (with depth limit)
                    if self.depth < MAX_DEPTH {
                        let inner_start = self.scanner.pos();
                        let mut paren_depth: u32 = 1;
                        while !self.scanner.is_at_end() && paren_depth > 0 {
                            match self.scanner.peek() {
                                Some(b'(') => {
                                    paren_depth += 1;
                                    self.scanner.advance();
                                }
                                Some(b')') => {
                                    paren_depth -= 1;
                                    if paren_depth == 0 {
                                        break;
                                    }
                                    self.scanner.advance();
                                }
                                Some(b'\'') => {
                                    self.scanner.advance();
                                    while let Some(qb) = self.scanner.peek() {
                                        self.scanner.advance();
                                        if qb == b'\'' {
                                            break;
                                        }
                                    }
                                }
                                Some(b'"') => {
                                    self.scanner.advance();
                                    while let Some(qb) = self.scanner.peek() {
                                        if qb == b'"' {
                                            self.scanner.advance();
                                            break;
                                        }
                                        if qb == b'\\' {
                                            self.scanner.advance();
                                        }
                                        self.scanner.advance();
                                    }
                                }
                                _ => {
                                    self.scanner.advance();
                                }
                            }
                        }
                        let inner_end = self.scanner.pos();

                        // Parse the inner content
                        let inner_input = unsafe {
                            std::slice::from_raw_parts(
                                self.scanner.remaining().as_ptr().sub(inner_end - inner_start),
                                inner_end - inner_start,
                            )
                        };

                        if !inner_input.is_empty() {
                            let mut sub = Parser::sub_parser(
                                inner_input,
                                self.classifier,
                                self.depth + 1,
                            );
                            let offset = inner_start as u32;
                            let before_len = out.len();
                            sub.parse(out);
                            // Adjust offsets of sub-parser results
                            for region in &mut out[before_len..] {
                                region.start += offset;
                                region.end += offset;
                            }
                        }

                        // Closing )
                        if self.scanner.peek() == Some(b')') {
                            let close_start = self.scanner.pos();
                            self.scanner.advance();
                            out.push(HighlightRegion {
                                start: close_start as u32,
                                end: self.scanner.pos() as u32,
                                style: TokenKind::CommandSubstitutionDelimiter as u8,
                            });
                        }
                    } else {
                        // Depth exceeded — consume as default
                        let mut paren_depth: u32 = 1;
                        while !self.scanner.is_at_end() && paren_depth > 0 {
                            match self.scanner.peek() {
                                Some(b'(') => {
                                    paren_depth += 1;
                                    self.scanner.advance();
                                }
                                Some(b')') => {
                                    paren_depth -= 1;
                                    self.scanner.advance();
                                }
                                _ => {
                                    self.scanner.advance();
                                }
                            }
                        }
                        out.push(HighlightRegion {
                            start: delim_end as u32,
                            end: self.scanner.pos() as u32,
                            style: TokenKind::Default as u8,
                        });
                    }
                }
                if self.expecting_command {
                    self.expecting_command = false;
                }
            }
            Some(b'{') => {
                // ${...} parameter expansion (with depth limit)
                self.scanner.advance(); // skip {
                if self.depth < MAX_DEPTH {
                    self.depth += 1;
                    let mut brace_depth: u32 = 1;
                    while !self.scanner.is_at_end() && brace_depth > 0 {
                        match self.scanner.peek() {
                            Some(b'{') => {
                                brace_depth += 1;
                                self.scanner.advance();
                            }
                            Some(b'}') => {
                                brace_depth -= 1;
                                self.scanner.advance();
                            }
                            Some(b'\\') => {
                                self.scanner.advance();
                                self.scanner.advance();
                            }
                            _ => {
                                self.scanner.advance();
                            }
                        }
                    }
                    self.depth -= 1;
                    out.push(HighlightRegion {
                        start: start as u32,
                        end: self.scanner.pos() as u32,
                        style: TokenKind::DollarDoubleQuoted as u8,
                    });
                } else {
                    // Depth exceeded — consume the rest as Default
                    let remaining_start = self.scanner.pos();
                    while !self.scanner.is_at_end() {
                        self.scanner.advance();
                    }
                    out.push(HighlightRegion {
                        start: start as u32,
                        end: remaining_start as u32,
                        style: TokenKind::Default as u8,
                    });
                    if self.scanner.pos() > remaining_start {
                        out.push(HighlightRegion {
                            start: remaining_start as u32,
                            end: self.scanner.pos() as u32,
                            style: TokenKind::Default as u8,
                        });
                    }
                }
                if self.expecting_command {
                    self.expecting_command = false;
                }
            }
            Some(b) if b.is_ascii_alphanumeric() || b == b'_' => {
                // $VAR — simple variable
                while self
                    .scanner
                    .peek()
                    .map_or(false, |b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    self.scanner.advance();
                }
                out.push(HighlightRegion {
                    start: start as u32,
                    end: self.scanner.pos() as u32,
                    style: TokenKind::DollarDoubleQuoted as u8,
                });
                if self.expecting_command {
                    self.expecting_command = false;
                }
            }
            Some(b'?') | Some(b'#') | Some(b'$') | Some(b'!') | Some(b'-') | Some(b'*')
            | Some(b'@') | Some(b'0'..=b'9') => {
                // Special variables: $?, $#, $$, $!, $-, $*, $@, $0-$9
                self.scanner.advance();
                out.push(HighlightRegion {
                    start: start as u32,
                    end: self.scanner.pos() as u32,
                    style: TokenKind::DollarDoubleQuoted as u8,
                });
            }
            _ => {
                // Bare $ at end of input or before non-var char
                out.push(HighlightRegion {
                    start: start as u32,
                    end: self.scanner.pos() as u32,
                    style: TokenKind::Default as u8,
                });
            }
        }
    }

    // ─── Backtick ───

    fn scan_backtick(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        self.scanner.advance(); // skip opening `

        out.push(HighlightRegion {
            start: start as u32,
            end: self.scanner.pos() as u32,
            style: TokenKind::BackQuotedDelimiter as u8,
        });

        let inner_start = self.scanner.pos();
        let mut closed = false;
        while let Some(b) = self.scanner.peek() {
            if b == b'`' {
                closed = true;
                break;
            }
            if b == b'\\' {
                self.scanner.advance(); // skip backslash
                self.scanner.advance(); // skip escaped char
            } else {
                self.scanner.advance();
            }
        }

        let inner_end = self.scanner.pos();
        if inner_end > inner_start {
            out.push(HighlightRegion {
                start: inner_start as u32,
                end: inner_end as u32,
                style: TokenKind::BackQuoted as u8,
            });
        }

        if closed {
            let close_start = self.scanner.pos();
            self.scanner.advance();
            out.push(HighlightRegion {
                start: close_start as u32,
                end: self.scanner.pos() as u32,
                style: TokenKind::BackQuotedDelimiter as u8,
            });
        }

        if self.expecting_command {
            self.expecting_command = false;
        }
    }

    // ─── History expansion ───

    fn scan_history_expansion(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        self.scanner.advance(); // skip !

        match self.scanner.peek() {
            Some(b'!') => {
                // !! — repeat last command
                self.scanner.advance();
            }
            Some(b'?') => {
                // !?string? — search in history
                self.scanner.advance(); // skip ?
                while let Some(b) = self.scanner.peek() {
                    if b == b'?' {
                        self.scanner.advance(); // consume closing ?
                        break;
                    }
                    if is_word_break(b) {
                        break;
                    }
                    self.scanner.advance();
                }
            }
            Some(b'{') => {
                // !{...} — history reference with braces
                self.scanner.advance(); // skip {
                while let Some(b) = self.scanner.peek() {
                    if b == b'}' {
                        self.scanner.advance();
                        break;
                    }
                    if is_word_break(b) {
                        break;
                    }
                    self.scanner.advance();
                }
            }
            _ => {
                // !word, !-n, !n, !$, !*, !#
                while let Some(b) = self.scanner.peek() {
                    if is_word_break(b) {
                        break;
                    }
                    // Stop at characters that end a history reference
                    if matches!(b, b'\'' | b'"' | b'`' | b'(' | b')' | b'{' | b'}') {
                        break;
                    }
                    self.scanner.advance();
                }
            }
        }

        out.push(HighlightRegion {
            start: start as u32,
            end: self.scanner.pos() as u32,
            style: TokenKind::HistoryExpansion as u8,
        });

        if self.expecting_command {
            self.expecting_command = false;
        }
    }

    fn scan_caret_substitution(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        self.scanner.advance(); // skip first ^

        // Scan old pattern
        while let Some(b) = self.scanner.peek() {
            if b == b'^' || is_word_break(b) {
                break;
            }
            self.scanner.advance();
        }

        // Consume second ^
        if self.scanner.peek() == Some(b'^') {
            self.scanner.advance();

            // Scan new pattern
            while let Some(b) = self.scanner.peek() {
                if b == b'^' || is_word_break(b) {
                    break;
                }
                self.scanner.advance();
            }

            // Optional closing ^
            if self.scanner.peek() == Some(b'^') {
                self.scanner.advance();
            }
        }

        out.push(HighlightRegion {
            start: start as u32,
            end: self.scanner.pos() as u32,
            style: TokenKind::HistoryExpansion as u8,
        });

        self.expecting_command = false;
    }

    // ─── Comment ───

    fn scan_comment(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        // Consume to end of input (or newline)
        while let Some(b) = self.scanner.peek() {
            if b == b'\n' {
                break;
            }
            self.scanner.advance();
        }
        out.push(HighlightRegion {
            start: start as u32,
            end: self.scanner.pos() as u32,
            style: TokenKind::Comment as u8,
        });
    }
}

/// Check if a byte sequence is a valid zsh identifier (for assignment detection).
fn is_valid_identifier(s: &[u8]) -> bool {
    if s.is_empty() {
        return false;
    }
    let first = s[0];
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    s[1..].iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Emit sub-regions for a path word: PathSeparator for `/`, path_kind for segments.
fn emit_path_subregions(
    word: &[u8],
    base_offset: usize,
    path_kind: TokenKind,
    out: &mut Vec<HighlightRegion>,
) {
    let mut i = 0;
    while i < word.len() {
        if word[i] == b'/' {
            // Emit PathSeparator for the `/`
            out.push(HighlightRegion {
                start: (base_offset + i) as u32,
                end: (base_offset + i + 1) as u32,
                style: TokenKind::PathSeparator as u8,
            });
            i += 1;
        } else {
            // Emit path segment until next `/` or end
            let seg_start = i;
            while i < word.len() && word[i] != b'/' {
                i += 1;
            }
            if i > seg_start {
                out.push(HighlightRegion {
                    start: (base_offset + seg_start) as u32,
                    end: (base_offset + i) as u32,
                    style: path_kind as u8,
                });
            }
        }
    }
}

/// Check if a byte sequence looks like a filesystem path.
fn looks_like_path(word: &[u8]) -> bool {
    if word.is_empty() {
        return false;
    }
    word[0] == b'/' || word[0] == b'~'
        || (word.len() >= 2 && word[0] == b'.' && word[1] == b'/')
        || (word.len() >= 3 && word[0] == b'.' && word[1] == b'.' && word[2] == b'/')
}
