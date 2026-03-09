use crate::classifier::{CommandClassifier, CommandType};
use crate::scanner::{is_word_break, CharClass, Scanner, CHAR_CLASS};
use crate::tokens::TokenKind;
use crate::HighlightRegion;

/// Maximum recursion depth for nested constructs (command substitution, etc.)
const MAX_DEPTH: u32 = 32;

/// Tracking data for an open bracket on the stack.
#[derive(Debug, Clone, Copy)]
pub struct BracketInfo {
    /// Byte offset of the opening bracket in the input buffer.
    pub open_pos: u32,
    /// Bracket type discriminant: 0=Paren, 1=Bracket, 2=Brace, 3=DoubleBracket.
    pub bracket_type: u8,
    /// Index into the output Vec<HighlightRegion> for the opening bracket.
    pub region_index: usize,
    /// Bracket nesting level at this point (1-3, cycling).
    pub level: u8,
}

/// Recorded matched bracket pair.
#[derive(Debug, Clone, Copy)]
pub struct BracketPair {
    /// Byte offset of opening bracket.
    pub open_pos: u32,
    /// Byte offset of closing bracket.
    pub close_pos: u32,
    /// Index of opening bracket region in output.
    pub open_region_idx: usize,
    /// Index of closing bracket region in output.
    pub close_region_idx: usize,
}

/// Parser context state machine.
/// Tracks what kind of token the parser expects next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseContext {
    /// Next word is in command position.
    CommandStart,
    /// Next word is an argument (not a command).
    Argument,
    /// After `for`/`select`: next word is the loop variable.
    ForVariable,
    /// After for variable: expecting `in` keyword.
    ForExpectIn,
    /// After `in` in for-loop: scanning list items.
    ForList,
    /// Inside C-style `for (( ))`.
    ForCStyle,
    /// After `case`: next word is the input expression.
    CaseInput,
    /// After case input: expecting `in` keyword.
    CaseExpectIn,
    /// Inside case patterns (before `)` ).
    CasePattern,
    /// Inside case clause code (between `)` and `;;` ).
    CaseCode,
}

impl ParseContext {
    /// Whether this context is a command position (next word classified as command).
    fn is_command_position(self) -> bool {
        matches!(self, ParseContext::CommandStart)
    }

    /// Whether the `in` keyword should be recognized as a reserved word.
    fn expects_in_keyword(self) -> bool {
        matches!(
            self,
            ParseContext::ForVariable
                | ParseContext::ForExpectIn
                | ParseContext::CaseInput
                | ParseContext::CaseExpectIn
        )
    }
}

/// Parser state
pub struct Parser<'a> {
    scanner: Scanner<'a>,
    classifier: &'a CommandClassifier,
    /// Parser context state.
    context: ParseContext,
    /// Current recursion depth.
    depth: u32,
    /// Visual bracket nesting level (continuous across contexts).
    bracket_depth: u32,
    /// Stack of open brackets for matching.
    bracket_stack: Vec<BracketInfo>,
    /// Matched bracket pairs recorded during parse.
    pub bracket_pairs: Vec<BracketPair>,
    /// Nesting depth inside case statements (for ;; detection).
    case_depth: u32,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a [u8], classifier: &'a CommandClassifier) -> Self {
        Parser {
            scanner: Scanner::new(input),
            classifier,
            context: ParseContext::CommandStart,
            depth: 0,
            bracket_depth: 0,
            bracket_stack: Vec::with_capacity(8),
            bracket_pairs: Vec::new(),
            case_depth: 0,
        }
    }

    /// Create a sub-parser for recursive parsing (e.g., inside command substitution).
    fn sub_parser(
        input: &'a [u8],
        classifier: &'a CommandClassifier,
        depth: u32,
        bracket_depth: u32,
    ) -> Self {
        Parser {
            scanner: Scanner::new(input),
            classifier,
            context: ParseContext::CommandStart,
            depth,
            bracket_depth,
            bracket_stack: Vec::with_capacity(8),
            bracket_pairs: Vec::new(),
            case_depth: 0,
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
                    self.context = ParseContext::CommandStart;
                }

                // Redirections
                CharClass::Less => self.scan_redirection(out),
                CharClass::Greater => self.scan_redirection(out),

                // Quoting
                CharClass::SingleQuote => self.scan_single_quote(out),
                CharClass::DoubleQuote => self.scan_double_quote(out),

                // Dollar (expansion or dollar-quote)
                CharClass::Dollar => {
                    let ctx_before = self.context;
                    let region_start = out.len();
                    self.scan_dollar(out);
                    // Restyle and transition for special contexts
                    if ctx_before == ParseContext::CaseInput {
                        // Restyle dollar expression as CaseInput
                        for r in &mut out[region_start..] {
                            r.style = TokenKind::CaseInput as u8;
                        }
                        self.context = ParseContext::CaseExpectIn;
                    } else if ctx_before == ParseContext::ForVariable {
                        // Restyle as ForVar
                        for r in &mut out[region_start..] {
                            r.style = TokenKind::ForVar as u8;
                        }
                        self.context = ParseContext::ForExpectIn;
                    }
                }

                // Backtick
                CharClass::Backtick => {
                    let ctx_before = self.context;
                    let region_start = out.len();
                    self.scan_backtick(out);
                    if ctx_before == ParseContext::CaseInput {
                        for r in &mut out[region_start..] {
                            r.style = TokenKind::CaseInput as u8;
                        }
                        self.context = ParseContext::CaseExpectIn;
                    } else if ctx_before == ParseContext::ForVariable {
                        for r in &mut out[region_start..] {
                            r.style = TokenKind::ForVar as u8;
                        }
                        self.context = ParseContext::ForExpectIn;
                    }
                }

                // Comment — # at word-initial position is always a comment
                // (in interactive mode INTERACTIVE_COMMENTS is set)
                CharClass::Hash => self.scan_comment(out),

                // Parentheses — bracket level tracking or standalone (( ))
                CharClass::ParenOpen => {
                    let start = self.scanner.pos();
                    // Check for (( )) arithmetic command or for (( )) C-style
                    if (self.context.is_command_position()
                        || self.context == ParseContext::ForVariable)
                        && self.scanner.peek_ahead(1) == Some(b'(')
                    {
                        // (( — arithmetic command
                        self.scanner.advance(); // skip first (
                        self.scanner.advance(); // skip second (
                        // Emit "((" as DoubleParen
                        out.push(HighlightRegion {
                            start: start as u32,
                            end: self.scanner.pos() as u32,
                            style: TokenKind::DoubleParen as u8,
                        });
                        // Find matching ))
                        let inner_start = self.scanner.pos();
                        let mut depth: u32 = 1;
                        while !self.scanner.is_at_end() {
                            match self.scanner.peek() {
                                Some(b'(') => {
                                    if self.scanner.peek_ahead(1) == Some(b'(') {
                                        depth += 1;
                                        self.scanner.advance();
                                        self.scanner.advance();
                                    } else {
                                        self.scanner.advance();
                                    }
                                }
                                Some(b')') => {
                                    if self.scanner.peek_ahead(1) == Some(b')')
                                        && depth == 1
                                    {
                                        break;
                                    } else if self.scanner.peek_ahead(1) == Some(b')') {
                                        depth -= 1;
                                        self.scanner.advance();
                                        self.scanner.advance();
                                    } else {
                                        self.scanner.advance();
                                    }
                                }
                                _ => {
                                    self.scanner.advance();
                                }
                            }
                        }
                        let inner_end = self.scanner.pos();
                        // Parse inner content with math sub-tokenizer
                        if inner_end > inner_start {
                            let inner_bytes =
                                &self.scanner.input()[inner_start..inner_end];
                            scan_math_inner(inner_bytes, inner_start as u32, out);
                        }
                        // Emit "))" as DoubleParen
                        if self.scanner.peek() == Some(b')') {
                            let close_start = self.scanner.pos();
                            self.scanner.advance(); // first )
                            self.scanner.advance(); // second )
                            out.push(HighlightRegion {
                                start: close_start as u32,
                                end: self.scanner.pos() as u32,
                                style: TokenKind::DoubleParen as u8,
                            });
                        }
                        self.context = ParseContext::Argument;
                    } else {
                        // Regular parenthesis — bracket level tracking
                        self.scanner.advance();
                        self.bracket_depth += 1;
                        let level_token = bracket_level_token(self.bracket_depth);
                        let region_index = out.len();
                        out.push(HighlightRegion {
                            start: start as u32,
                            end: self.scanner.pos() as u32,
                            style: level_token as u8,
                        });
                        self.bracket_stack.push(BracketInfo {
                            open_pos: start as u32,
                            bracket_type: 0, // Paren
                            region_index,
                            level: ((self.bracket_depth - 1) % 3 + 1) as u8,
                        });
                        self.context = ParseContext::CommandStart;
                    }
                }
                CharClass::ParenClose => {
                    let start = self.scanner.pos();
                    self.scanner.advance();
                    if self.context == ParseContext::CasePattern {
                        // `)` in case pattern → CaseParentheses
                        out.push(HighlightRegion {
                            start: start as u32,
                            end: self.scanner.pos() as u32,
                            style: TokenKind::CaseParentheses as u8,
                        });
                        self.context = ParseContext::CommandStart;
                    } else if let Some(info) = self.bracket_stack.pop() {
                        // Matched bracket — use same level
                        let level_token = bracket_level_token(info.level as u32);
                        let close_region_idx = out.len();
                        out.push(HighlightRegion {
                            start: start as u32,
                            end: self.scanner.pos() as u32,
                            style: level_token as u8,
                        });
                        self.bracket_pairs.push(BracketPair {
                            open_pos: info.open_pos,
                            close_pos: start as u32,
                            open_region_idx: info.region_index,
                            close_region_idx,
                        });
                        self.bracket_depth = self.bracket_depth.saturating_sub(1);
                    } else {
                        // Unmatched close bracket — error
                        out.push(HighlightRegion {
                            start: start as u32,
                            end: self.scanner.pos() as u32,
                            style: TokenKind::Unknown as u8,
                        });
                    }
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
                    if self.context.is_command_position() {
                        self.scan_caret_substitution(out);
                    } else {
                        self.scan_word(out);
                    }
                }

                // Everything else — a word
                _ => self.scan_word(out),
            }
        }

        // Finalize: restyle unmatched open brackets as error
        self.finalize_brackets(out);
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

        // NumericFd detection: all-digit word followed by < or > (not in ForList context)
        if !has_glob
            && !has_equals
            && !matches!(self.context, ParseContext::ForList | ParseContext::ForVariable)
            && !word.is_empty()
            && word.iter().all(|&b| b.is_ascii_digit())
        {
            if let Some(next) = self.scanner.peek() {
                if next == b'<' || next == b'>' {
                    out.push(HighlightRegion {
                        start: start as u32,
                        end: end as u32,
                        style: TokenKind::NumericFd as u8,
                    });
                    // Don't update context — the redirection scanner handles that
                    return;
                }
            }
        }

        let kind = self.classify_word(word, has_glob, has_equals, equals_pos);

        // For path tokens, emit sub-regions for path separators
        // Autodirectory segments use PathToDir style (themed via [paths] section)
        if matches!(kind, TokenKind::Path | TokenKind::PathToDir | TokenKind::Autodirectory) {
            let segment_kind = if kind == TokenKind::Autodirectory { TokenKind::PathToDir } else { kind };
            emit_path_subregions(word, start, segment_kind, out);
        } else if kind == TokenKind::Assign {
            emit_assign_subregions(word, start, equals_pos, out);
        } else {
            out.push(HighlightRegion {
                start: start as u32,
                end: end as u32,
                style: kind as u8,
            });
        }

        // GlobbingExt: if we just emitted Globbing and next char is `(`, consume qualifier
        if kind == TokenKind::Globbing {
            if let Some(b'(') = self.scanner.peek() {
                let ext_start = self.scanner.pos();
                self.scanner.advance(); // consume (
                // Scan to matching )
                let mut found_close = false;
                while let Some(b) = self.scanner.peek() {
                    self.scanner.advance();
                    if b == b')' {
                        found_close = true;
                        break;
                    }
                }
                if found_close {
                    out.push(HighlightRegion {
                        start: ext_start as u32,
                        end: self.scanner.pos() as u32,
                        style: TokenKind::GlobbingExt as u8,
                    });
                } else {
                    // Unterminated — extend the Globbing region to include `(`
                    if let Some(last) = out.last_mut() {
                        last.end = self.scanner.pos() as u32;
                    }
                }
            }
        }

        // Update parser state based on what we just classified
        match kind {
            TokenKind::CommandSeparator => {
                self.context = ParseContext::CommandStart;
            }
            TokenKind::ForVar => {
                self.context = ParseContext::ForExpectIn;
            }
            TokenKind::ForOper => {
                // `in` in for-loop → next items are for-list
                self.context = ParseContext::ForList;
            }
            TokenKind::CaseInput => {
                self.context = ParseContext::CaseExpectIn;
            }
            TokenKind::CaseCondition => {
                // Stay in CasePattern
            }
            TokenKind::ReservedWord => {
                // After certain reserved words, the next word is still command-like
                if word == b"do" || word == b"then" || word == b"else" || word == b"elif"
                    || word == b"{" || word == b"!"
                {
                    self.context = ParseContext::CommandStart;
                } else if word == b"for" || word == b"select" {
                    self.context = ParseContext::ForVariable;
                } else if word == b"case" {
                    self.case_depth += 1;
                    self.context = ParseContext::CaseInput;
                } else if word == b"esac" {
                    self.case_depth = self.case_depth.saturating_sub(1);
                    self.context = ParseContext::Argument;
                } else if word == b"in"
                    && matches!(
                        self.context,
                        ParseContext::CaseExpectIn
                    )
                {
                    self.context = ParseContext::CasePattern;
                } else {
                    self.context = ParseContext::Argument;
                }
            }
            TokenKind::Precommand => {
                // After precommand, next word is still a command
                self.context = ParseContext::CommandStart;
            }
            _ => {
                if self.context.is_command_position() {
                    self.context = ParseContext::Argument;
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
        // For-loop variable: the word after `for`/`select`
        if self.context == ParseContext::ForVariable {
            return TokenKind::ForVar;
        }

        // For-loop `in` keyword → ForOper
        if self.context == ParseContext::ForExpectIn && word == b"in" {
            return TokenKind::ForOper;
        }

        // For-list: `do` transitions to command start (still ReservedWord)
        if self.context == ParseContext::ForList && word == b"do" {
            return TokenKind::ReservedWord;
        }

        // For-list: all-digit words are ForNum
        if self.context == ParseContext::ForList
            && !word.is_empty()
            && word.iter().all(|&b| b.is_ascii_digit())
        {
            return TokenKind::ForNum;
        }

        // Case input: word after `case`
        if self.context == ParseContext::CaseInput {
            return TokenKind::CaseInput;
        }

        // Case `in` keyword
        if self.context == ParseContext::CaseExpectIn && word == b"in" {
            return TokenKind::ReservedWord;
        }

        // Case pattern: words before `)` in case clause
        if self.context == ParseContext::CasePattern {
            if word == b"esac" {
                return TokenKind::ReservedWord;
            }
            return TokenKind::CaseCondition;
        }

        // Check `in` after for/case/select — `in` appears in argument position
        if self.context.expects_in_keyword() && word == b"in" {
            return TokenKind::ReservedWord;
        }

        // Assignment: VAR=value or VAR[idx]=value (equals not at position 0)
        if has_equals && equals_pos > 0 && self.context.is_command_position() {
            let left = &word[..equals_pos];
            if is_valid_identifier(left) || is_array_assign_left(left) {
                return TokenKind::Assign;
            }
        }

        if self.context.is_command_position() {

            // Classify via C callback
            let cmd_type = self.classifier.classify_command(word);
            let base_kind = match cmd_type {
                CommandType::Builtin => TokenKind::Builtin,
                CommandType::External => TokenKind::Command,
                CommandType::Function => TokenKind::Function,
                CommandType::Alias => TokenKind::Alias,
                CommandType::Reserved => TokenKind::ReservedWord,
                CommandType::Precommand => TokenKind::Precommand,
                CommandType::Hashed => TokenKind::HashedCommand,
                CommandType::Unknown => TokenKind::Unknown,
            };
            // Override for specific command-point tokens
            if word == b"[" && matches!(base_kind, TokenKind::Builtin) {
                TokenKind::SingleSqBracket
            } else if word == b"[[" && matches!(base_kind, TokenKind::ReservedWord) {
                TokenKind::DoubleSqBracket
            } else if matches!(base_kind, TokenKind::Unknown) && looks_like_path(word) {
                // Unknown command that looks like a path — check filesystem
                let path_type = self.classifier.path_type(word);
                if path_type == 2 {
                    TokenKind::Autodirectory
                } else if path_type == 1 {
                    TokenKind::Path
                } else {
                    base_kind
                }
            } else {
                base_kind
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

        // In CasePattern context, `|` is pattern alternation, not a pipe
        if self.context == ParseContext::CasePattern {
            out.push(HighlightRegion {
                start: start as u32,
                end: self.scanner.pos() as u32,
                style: TokenKind::CaseCondition as u8,
            });
            // Stay in CasePattern — don't transition to CommandStart
            return;
        }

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
        self.context = ParseContext::CommandStart;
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
        self.context = ParseContext::CommandStart;
    }

    fn scan_semi(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();
        self.scanner.advance(); // consume ;

        // ;; for case patterns
        let is_double = self.scanner.peek() == Some(b';');
        if is_double {
            self.scanner.advance();
        }

        // In ForList context, `;` is a for-separator
        if self.context == ParseContext::ForList && !is_double {
            out.push(HighlightRegion {
                start: start as u32,
                end: self.scanner.pos() as u32,
                style: TokenKind::ForSep as u8,
            });
            self.context = ParseContext::CommandStart;
        } else if is_double && self.case_depth > 0 {
            // ;; inside case → transition to CasePattern
            out.push(HighlightRegion {
                start: start as u32,
                end: self.scanner.pos() as u32,
                style: TokenKind::CommandSeparator as u8,
            });
            self.context = ParseContext::CasePattern;
        } else {
            out.push(HighlightRegion {
                start: start as u32,
                end: self.scanner.pos() as u32,
                style: TokenKind::CommandSeparator as u8,
            });
            self.context = ParseContext::CommandStart;
        }
    }

    fn scan_redirection(&mut self, out: &mut Vec<HighlightRegion>) {
        let start = self.scanner.pos();

        let b = self.scanner.peek().unwrap();
        self.scanner.advance();

        // Handle >> or >| or >& or << or <<< or <& etc.
        if let Some(next) = self.scanner.peek() {
            match (b, next) {
                (b'<', b'<') => {
                    self.scanner.advance(); // second <
                    if self.scanner.peek() == Some(b'<') {
                        // <<< here-string
                        self.scanner.advance(); // third <
                        out.push(HighlightRegion {
                            start: start as u32,
                            end: self.scanner.pos() as u32,
                            style: TokenKind::HereStringTri as u8,
                        });
                        self.scan_here_string_body(out);
                        return;
                    } else {
                        // << here-document delimiter
                        out.push(HighlightRegion {
                            start: start as u32,
                            end: self.scanner.pos() as u32,
                            style: TokenKind::HereStringTri as u8,
                        });
                        // Scan the delimiter word as HereStringText
                        self.scanner.skip_whitespace();
                        let word_start = self.scanner.pos();
                        while let Some(wb) = self.scanner.peek() {
                            if is_word_break(wb) || wb == b'\n' {
                                break;
                            }
                            self.scanner.advance();
                        }
                        if self.scanner.pos() > word_start {
                            out.push(HighlightRegion {
                                start: word_start as u32,
                                end: self.scanner.pos() as u32,
                                style: TokenKind::HereStringText as u8,
                            });
                        }
                        return;
                    }
                }
                (b'>', b'>') | (b'>', b'|') | (b'>', b'&') | (b'<', b'&')
                | (b'<', b'>') => {
                    self.scanner.advance();
                }
                _ => {}
            }
        }

        // After >& check for fd number like >&2
        if self.scanner.peek().map_or(false, |b| b.is_ascii_digit()) {
            while self.scanner.peek().map_or(false, |b| b.is_ascii_digit()) {
                self.scanner.advance();
            }
        }

        out.push(HighlightRegion {
            start: start as u32,
            end: self.scanner.pos() as u32,
            style: TokenKind::Redirection as u8,
        });
    }

    /// Scan the body of a here-string after <<<.
    /// Handles quoted and unquoted forms, scanning for $var references.
    fn scan_here_string_body(&mut self, out: &mut Vec<HighlightRegion>) {
        self.scanner.skip_whitespace();
        let body_start = self.scanner.pos();

        match self.scanner.peek() {
            Some(b'\'') => {
                // Single-quoted: no variable expansion
                self.scanner.advance(); // skip '
                let _text_start = self.scanner.pos();
                while let Some(qb) = self.scanner.peek() {
                    self.scanner.advance();
                    if qb == b'\'' {
                        break;
                    }
                }
                out.push(HighlightRegion {
                    start: body_start as u32,
                    end: self.scanner.pos() as u32,
                    style: TokenKind::HereStringText as u8,
                });
            }
            Some(b'"') => {
                // Double-quoted: scan for $var references
                self.scanner.advance(); // skip "
                let mut seg_start = self.scanner.pos();
                while let Some(qb) = self.scanner.peek() {
                    if qb == b'"' {
                        // Emit remaining text
                        if self.scanner.pos() > seg_start {
                            out.push(HighlightRegion {
                                start: seg_start as u32,
                                end: self.scanner.pos() as u32,
                                style: TokenKind::HereStringText as u8,
                            });
                        }
                        self.scanner.advance(); // skip closing "
                        // Emit the quotes as part of the text
                        break;
                    }
                    if qb == b'$' {
                        // Emit text before $
                        if self.scanner.pos() > seg_start {
                            out.push(HighlightRegion {
                                start: seg_start as u32,
                                end: self.scanner.pos() as u32,
                                style: TokenKind::HereStringText as u8,
                            });
                        }
                        let var_start = self.scanner.pos();
                        self.scanner.advance(); // skip $
                        // Scan variable name
                        if self.scanner.peek().map_or(false, |b| {
                            b.is_ascii_alphanumeric() || b == b'_' || b == b'{' || b == b'('
                        }) {
                            if self.scanner.peek() == Some(b'{') {
                                // ${...}
                                self.scanner.advance();
                                while let Some(vb) = self.scanner.peek() {
                                    self.scanner.advance();
                                    if vb == b'}' {
                                        break;
                                    }
                                }
                            } else {
                                while self.scanner.peek().map_or(false, |b| {
                                    b.is_ascii_alphanumeric() || b == b'_'
                                }) {
                                    self.scanner.advance();
                                }
                            }
                        }
                        out.push(HighlightRegion {
                            start: var_start as u32,
                            end: self.scanner.pos() as u32,
                            style: TokenKind::HereStringVar as u8,
                        });
                        seg_start = self.scanner.pos();
                        continue;
                    }
                    if qb == b'\\' {
                        self.scanner.advance(); // skip backslash
                        self.scanner.advance(); // skip next char
                        continue;
                    }
                    self.scanner.advance();
                }
                // Handle unclosed quote
                if self.scanner.is_at_end() && seg_start < self.scanner.pos() {
                    out.push(HighlightRegion {
                        start: seg_start as u32,
                        end: self.scanner.pos() as u32,
                        style: TokenKind::HereStringText as u8,
                    });
                }
            }
            Some(_) => {
                // Unquoted: scan word with $var detection
                let mut seg_start = self.scanner.pos();
                while let Some(wb) = self.scanner.peek() {
                    if is_word_break(wb) || wb == b'\n' {
                        break;
                    }
                    if wb == b'$' {
                        if self.scanner.pos() > seg_start {
                            out.push(HighlightRegion {
                                start: seg_start as u32,
                                end: self.scanner.pos() as u32,
                                style: TokenKind::HereStringText as u8,
                            });
                        }
                        let var_start = self.scanner.pos();
                        self.scanner.advance();
                        if self.scanner.peek().map_or(false, |b| {
                            b.is_ascii_alphanumeric() || b == b'_' || b == b'{'
                        }) {
                            if self.scanner.peek() == Some(b'{') {
                                self.scanner.advance();
                                while let Some(vb) = self.scanner.peek() {
                                    self.scanner.advance();
                                    if vb == b'}' {
                                        break;
                                    }
                                }
                            } else {
                                while self.scanner.peek().map_or(false, |b| {
                                    b.is_ascii_alphanumeric() || b == b'_'
                                }) {
                                    self.scanner.advance();
                                }
                            }
                        }
                        out.push(HighlightRegion {
                            start: var_start as u32,
                            end: self.scanner.pos() as u32,
                            style: TokenKind::HereStringVar as u8,
                        });
                        seg_start = self.scanner.pos();
                        continue;
                    }
                    self.scanner.advance();
                }
                if self.scanner.pos() > seg_start {
                    out.push(HighlightRegion {
                        start: seg_start as u32,
                        end: self.scanner.pos() as u32,
                        style: TokenKind::HereStringText as u8,
                    });
                }
            }
            None => {}
        }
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

        if self.context.is_command_position() {
            self.context = ParseContext::Argument;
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

        if self.context.is_command_position() {
            self.context = ParseContext::Argument;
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
                if self.context.is_command_position() {
                    self.context = ParseContext::Argument;
                }
            }
            Some(b'(') => {
                self.scanner.advance(); // skip (
                if self.scanner.peek() == Some(b'(') {
                    // $(( — arithmetic expansion with sub-token highlighting
                    self.scanner.advance(); // skip second (
                    let delim_end = self.scanner.pos();
                    // Emit "$((  " as DoubleParen
                    out.push(HighlightRegion {
                        start: start as u32,
                        end: delim_end as u32,
                        style: TokenKind::DoubleParen as u8,
                    });
                    // Find matching )) — track paren depth
                    let inner_start = self.scanner.pos();
                    let mut depth: u32 = 1; // already inside $(( so depth=1
                    while !self.scanner.is_at_end() {
                        match self.scanner.peek() {
                            Some(b'(') => {
                                if self.scanner.peek_ahead(1) == Some(b'(') {
                                    depth += 1;
                                    self.scanner.advance();
                                    self.scanner.advance();
                                } else {
                                    self.scanner.advance();
                                }
                            }
                            Some(b')') => {
                                if self.scanner.peek_ahead(1) == Some(b')') && depth == 1 {
                                    // Found matching ))
                                    break;
                                } else if self.scanner.peek_ahead(1) == Some(b')') {
                                    depth -= 1;
                                    self.scanner.advance();
                                    self.scanner.advance();
                                } else {
                                    self.scanner.advance();
                                }
                            }
                            _ => {
                                self.scanner.advance();
                            }
                        }
                    }
                    let inner_end = self.scanner.pos();
                    // Parse inner content with math sub-tokenizer
                    if inner_end > inner_start {
                        let inner_bytes = &self.scanner.input()[inner_start..inner_end];
                        scan_math_inner(inner_bytes, inner_start as u32, out);
                    }
                    // Emit "))" as DoubleParen (if found)
                    if self.scanner.peek() == Some(b')') {
                        let close_start = self.scanner.pos();
                        self.scanner.advance(); // first )
                        self.scanner.advance(); // second )
                        out.push(HighlightRegion {
                            start: close_start as u32,
                            end: self.scanner.pos() as u32,
                            style: TokenKind::DoubleParen as u8,
                        });
                    }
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
                                self.bracket_depth,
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
                if self.context.is_command_position() {
                    self.context = ParseContext::Argument;
                }
            }
            Some(b'{') => {
                // ${...} parameter expansion with sub-token highlighting
                self.scanner.advance(); // skip {
                let delim_end = self.scanner.pos();
                // Emit "${" as DollarDoubleQuoted (delimiter)
                out.push(HighlightRegion {
                    start: start as u32,
                    end: delim_end as u32,
                    style: TokenKind::DollarDoubleQuoted as u8,
                });

                if self.depth < MAX_DEPTH {
                    self.depth += 1;
                    // Find matching } — track brace depth
                    let inner_start = self.scanner.pos();
                    let _saved_pos = inner_start;
                    let mut brace_depth: u32 = 1;
                    while !self.scanner.is_at_end() && brace_depth > 0 {
                        match self.scanner.peek() {
                            Some(b'{') => {
                                brace_depth += 1;
                                self.scanner.advance();
                            }
                            Some(b'}') => {
                                brace_depth -= 1;
                                if brace_depth > 0 {
                                    self.scanner.advance();
                                }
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
                    let inner_end = self.scanner.pos();
                    self.depth -= 1;

                    // Parse inner content with param expansion sub-tokenizer
                    if inner_end > inner_start {
                        let inner_bytes = &self.scanner.input()[inner_start..inner_end];
                        scan_param_expansion_inner(inner_bytes, inner_start as u32, out);
                    }

                    // Emit "}" as DollarDoubleQuoted (delimiter)
                    if self.scanner.peek() == Some(b'}') {
                        let close_start = self.scanner.pos();
                        self.scanner.advance();
                        out.push(HighlightRegion {
                            start: close_start as u32,
                            end: self.scanner.pos() as u32,
                            style: TokenKind::DollarDoubleQuoted as u8,
                        });
                    }
                } else {
                    // Depth exceeded — consume the rest as Default
                    while !self.scanner.is_at_end() {
                        self.scanner.advance();
                    }
                    out.push(HighlightRegion {
                        start: delim_end as u32,
                        end: self.scanner.pos() as u32,
                        style: TokenKind::Default as u8,
                    });
                }
                if self.context.is_command_position() {
                    self.context = ParseContext::Argument;
                }
            }
            Some(b) if b.is_ascii_alphanumeric() || b == b'_' => {
                // $VAR — simple variable reference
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
                    style: TokenKind::Variable as u8,
                });
                if self.context.is_command_position() {
                    self.context = ParseContext::Argument;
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

        if self.context.is_command_position() {
            self.context = ParseContext::Argument;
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

        if self.context.is_command_position() {
            self.context = ParseContext::Argument;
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

        self.context = ParseContext::Argument;
    }

    // ─── Bracket finalization ───

    /// After parse completes, restyle any unmatched open brackets as Unknown (error).
    fn finalize_brackets(&mut self, out: &mut Vec<HighlightRegion>) {
        for info in &self.bracket_stack {
            if info.region_index < out.len() {
                out[info.region_index].style = TokenKind::Unknown as u8;
            }
        }
        self.bracket_stack.clear();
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

/// Check if a byte is a math operator character.
fn is_math_operator(b: u8) -> bool {
    matches!(
        b,
        b'+' | b'-' | b'*' | b'/' | b'%' | b'&' | b'|' | b'^' | b'~' | b'!' | b'='
            | b'<' | b'>' | b'?' | b':' | b','
    )
}

/// Mini-tokenizer for math expression content (inside `$(( ))` or `(( ))`).
/// Classifies each token as MathVar, MathNum, Default (operators), or MathErr.
fn scan_math_inner(input: &[u8], base_offset: u32, out: &mut Vec<HighlightRegion>) {
    let mut i = 0;
    while i < input.len() {
        let b = input[i];

        // Skip whitespace
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        // Variable name: [a-zA-Z_][a-zA-Z0-9_]*
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < input.len() && (input[i].is_ascii_alphanumeric() || input[i] == b'_') {
                i += 1;
            }
            out.push(HighlightRegion {
                start: base_offset + start as u32,
                end: base_offset + i as u32,
                style: TokenKind::MathVar as u8,
            });
            continue;
        }

        // Number: [0-9]+ (including 0x, 0b, base#digits)
        if b.is_ascii_digit() {
            let start = i;
            if b == b'0' && i + 1 < input.len() {
                match input[i + 1] {
                    b'x' | b'X' => {
                        i += 2;
                        while i < input.len() && input[i].is_ascii_hexdigit() {
                            i += 1;
                        }
                    }
                    b'b' | b'B' => {
                        i += 2;
                        while i < input.len() && matches!(input[i], b'0' | b'1') {
                            i += 1;
                        }
                    }
                    _ => {
                        while i < input.len() && input[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                }
            } else {
                while i < input.len() && input[i].is_ascii_digit() {
                    i += 1;
                }
            }
            // base#digits notation
            if i < input.len() && input[i] == b'#' {
                i += 1;
                while i < input.len() && input[i].is_ascii_alphanumeric() {
                    i += 1;
                }
            }
            out.push(HighlightRegion {
                start: base_offset + start as u32,
                end: base_offset + i as u32,
                style: TokenKind::MathNum as u8,
            });
            continue;
        }

        // Operators
        if is_math_operator(b) {
            let start = i;
            i += 1;
            // Multi-char operators: **, <<, >>, <=, >=, ==, !=, &&, ||, +=, -=, etc.
            if i < input.len() {
                let next = input[i];
                if matches!(
                    (b, next),
                    (b'+', b'=')
                        | (b'-', b'=')
                        | (b'*', b'=')
                        | (b'/', b'=')
                        | (b'%', b'=')
                        | (b'&', b'=')
                        | (b'|', b'=')
                        | (b'^', b'=')
                        | (b'<', b'<')
                        | (b'>', b'>')
                        | (b'<', b'=')
                        | (b'>', b'=')
                        | (b'=', b'=')
                        | (b'!', b'=')
                        | (b'&', b'&')
                        | (b'|', b'|')
                        | (b'*', b'*')
                ) {
                    i += 1;
                    // Triple-char: <<=, >>=, **=
                    if i < input.len()
                        && input[i] == b'='
                        && matches!((b, next), (b'<', b'<') | (b'>', b'>') | (b'*', b'*'))
                    {
                        i += 1;
                    }
                }
            }
            out.push(HighlightRegion {
                start: base_offset + start as u32,
                end: base_offset + i as u32,
                style: TokenKind::Default as u8,
            });
            continue;
        }

        // Grouping parens/brackets — Default
        if matches!(b, b'(' | b')' | b'[' | b']') {
            out.push(HighlightRegion {
                start: base_offset + i as u32,
                end: base_offset + (i + 1) as u32,
                style: TokenKind::Default as u8,
            });
            i += 1;
            continue;
        }

        // Dollar variable reference inside math
        if b == b'$' {
            let start = i;
            i += 1;
            if i < input.len() && (input[i].is_ascii_alphanumeric() || input[i] == b'_') {
                while i < input.len() && (input[i].is_ascii_alphanumeric() || input[i] == b'_') {
                    i += 1;
                }
            }
            out.push(HighlightRegion {
                start: base_offset + start as u32,
                end: base_offset + i as u32,
                style: TokenKind::MathVar as u8,
            });
            continue;
        }

        // Semicolons (for C-style for)
        if b == b';' {
            out.push(HighlightRegion {
                start: base_offset + i as u32,
                end: base_offset + (i + 1) as u32,
                style: TokenKind::Default as u8,
            });
            i += 1;
            continue;
        }

        // Anything else — MathErr
        out.push(HighlightRegion {
            start: base_offset + i as u32,
            end: base_offset + (i + 1) as u32,
            style: TokenKind::MathErr as u8,
        });
        i += 1;
    }
}

/// Mini-tokenizer for parameter expansion content (inside `${...}`).
/// Classifies: prefix ops → ParamOper, variable name → ParamVar,
/// operators (:-,:=,//,%%,...) → ParamOper, default value → ParamDefault.
fn scan_param_expansion_inner(input: &[u8], base_offset: u32, out: &mut Vec<HighlightRegion>) {
    if input.is_empty() {
        return;
    }
    let mut i = 0;

    // Phase 1: Detect prefix operators (#, !, ~, ^, +, =)
    // These appear at the very start: ${#var}, ${!var}, etc.
    if i < input.len() {
        match input[i] {
            b'#' | b'!' | b'~' | b'^' | b'+' | b'=' => {
                let op_start = i;
                i += 1;
                // ## is a double-prefix
                if i < input.len() && input[i] == input[op_start] && input[op_start] == b'#' {
                    i += 1;
                }
                out.push(HighlightRegion {
                    start: base_offset + op_start as u32,
                    end: base_offset + i as u32,
                    style: TokenKind::ParamOper as u8,
                });
            }
            _ => {}
        }
    }

    // Phase 2: Scan variable name
    let var_start = i;
    if i < input.len() && (input[i].is_ascii_alphabetic() || input[i] == b'_') {
        i += 1;
        while i < input.len() && (input[i].is_ascii_alphanumeric() || input[i] == b'_') {
            i += 1;
        }
        out.push(HighlightRegion {
            start: base_offset + var_start as u32,
            end: base_offset + i as u32,
            style: TokenKind::ParamVar as u8,
        });
    } else if i < input.len() && input[i].is_ascii_digit() {
        // Positional parameter: ${1}, ${10}
        while i < input.len() && input[i].is_ascii_digit() {
            i += 1;
        }
        out.push(HighlightRegion {
            start: base_offset + var_start as u32,
            end: base_offset + i as u32,
            style: TokenKind::ParamVar as u8,
        });
    } else if i < input.len() && matches!(input[i], b'?' | b'#' | b'$' | b'!' | b'-' | b'*' | b'@' | b'0') {
        // Special variable: ${?}, ${#}, etc.
        i += 1;
        out.push(HighlightRegion {
            start: base_offset + var_start as u32,
            end: base_offset + i as u32,
            style: TokenKind::ParamVar as u8,
        });
    }

    // Phase 3: Detect subscript [...]
    if i < input.len() && input[i] == b'[' {
        let sub_start = i;
        i += 1;
        let mut bracket_depth = 1u32;
        while i < input.len() && bracket_depth > 0 {
            match input[i] {
                b'[' => bracket_depth += 1,
                b']' => bracket_depth -= 1,
                _ => {}
            }
            i += 1;
        }
        out.push(HighlightRegion {
            start: base_offset + sub_start as u32,
            end: base_offset + i as u32,
            style: TokenKind::Default as u8,
        });
    }

    // Phase 4: Detect operator
    if i >= input.len() {
        return; // Simple ${var} — no operator
    }

    let op_start = i;
    // Possible operators: :-, :=, :+, :?, %, %%, #, ##, /, //, :
    // Also: :-  -  :=  =  :+  +  :?  ?
    let has_colon = input[i] == b':';
    if has_colon {
        i += 1;
    }

    if i < input.len() {
        match input[i] {
            b'-' | b'=' | b'+' | b'?' => {
                i += 1;
                out.push(HighlightRegion {
                    start: base_offset + op_start as u32,
                    end: base_offset + i as u32,
                    style: TokenKind::ParamOper as u8,
                });
            }
            b'%' => {
                i += 1;
                if i < input.len() && input[i] == b'%' {
                    i += 1;
                }
                out.push(HighlightRegion {
                    start: base_offset + op_start as u32,
                    end: base_offset + i as u32,
                    style: TokenKind::ParamOper as u8,
                });
            }
            b'#' if !has_colon => {
                i += 1;
                if i < input.len() && input[i] == b'#' {
                    i += 1;
                }
                out.push(HighlightRegion {
                    start: base_offset + op_start as u32,
                    end: base_offset + i as u32,
                    style: TokenKind::ParamOper as u8,
                });
            }
            b'/' => {
                i += 1;
                if i < input.len() && input[i] == b'/' {
                    i += 1;
                }
                out.push(HighlightRegion {
                    start: base_offset + op_start as u32,
                    end: base_offset + i as u32,
                    style: TokenKind::ParamOper as u8,
                });
            }
            _ if has_colon => {
                // Just a colon with no following op — emit as ParamOper
                out.push(HighlightRegion {
                    start: base_offset + op_start as u32,
                    end: base_offset + i as u32,
                    style: TokenKind::ParamOper as u8,
                });
            }
            _ => {
                // No recognized operator — treat remaining as ParamDefault
                out.push(HighlightRegion {
                    start: base_offset + op_start as u32,
                    end: base_offset + input.len() as u32,
                    style: TokenKind::ParamDefault as u8,
                });
                return;
            }
        }
    }

    // Phase 5: Remaining content → ParamDefault
    if i < input.len() {
        out.push(HighlightRegion {
            start: base_offset + i as u32,
            end: base_offset + input.len() as u32,
            style: TokenKind::ParamDefault as u8,
        });
    }
}

/// Get the bracket level TokenKind for a given depth (1-indexed, cycling 1-2-3).
fn bracket_level_token(depth: u32) -> TokenKind {
    match ((depth - 1) % 3) + 1 {
        1 => TokenKind::BracketLevel1,
        2 => TokenKind::BracketLevel2,
        3 => TokenKind::BracketLevel3,
        _ => unreachable!(),
    }
}

/// Check if a byte sequence is a valid zsh identifier (for assignment detection).
/// Check if a byte sequence looks like `identifier[...]` (array assignment left side).
fn is_array_assign_left(s: &[u8]) -> bool {
    if let Some(bracket_pos) = s.iter().position(|&b| b == b'[') {
        if bracket_pos == 0 {
            return false;
        }
        // Part before [ must be a valid identifier
        let ident = &s[..bracket_pos];
        if !is_valid_identifier(ident) {
            return false;
        }
        // Must end with ]
        s.last() == Some(&b']')
    } else {
        false
    }
}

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

/// Emit sub-regions for a path word: PathTilde for `~`, PathSeparator for `/`, path_kind for segments.
fn emit_path_subregions(
    word: &[u8],
    base_offset: usize,
    path_kind: TokenKind,
    out: &mut Vec<HighlightRegion>,
) {
    let mut i = 0;

    // Detect leading ~ or ~username at position 0
    if !word.is_empty() && word[0] == b'~' {
        i = 1;
        // Scan past username chars: [a-zA-Z0-9_.-]
        while i < word.len() && (word[i].is_ascii_alphanumeric() || word[i] == b'_' || word[i] == b'.' || word[i] == b'-') {
            i += 1;
        }
        out.push(HighlightRegion {
            start: base_offset as u32,
            end: (base_offset + i) as u32,
            style: TokenKind::PathTilde as u8,
        });
    }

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

/// Split an assignment word into sub-regions when it contains array brackets.
///
/// `arr[idx]=value` → Assign(`arr`) + AssignArrayBracket(`[idx]`) + Assign(`=value`)
/// Plain `var=value` → single Assign region.
fn emit_assign_subregions(
    word: &[u8],
    base_offset: usize,
    equals_pos: usize,
    out: &mut Vec<HighlightRegion>,
) {
    // Look for `[` in the identifier part (before `=`)
    let left = &word[..equals_pos];
    if let Some(bracket_start) = left.iter().position(|&b| b == b'[') {
        // Find matching `]` — scan from bracket_start to equals_pos
        if let Some(rel_close) = left[bracket_start..].iter().rposition(|&b| b == b']') {
            let bracket_end = bracket_start + rel_close + 1; // inclusive of ]
            // Emit identifier part: word[..bracket_start]
            if bracket_start > 0 {
                out.push(HighlightRegion {
                    start: base_offset as u32,
                    end: (base_offset + bracket_start) as u32,
                    style: TokenKind::Assign as u8,
                });
            }
            // Emit bracket part: word[bracket_start..bracket_end]
            out.push(HighlightRegion {
                start: (base_offset + bracket_start) as u32,
                end: (base_offset + bracket_end) as u32,
                style: TokenKind::AssignArrayBracket as u8,
            });
            // Emit =value part: word[equals_pos..]
            out.push(HighlightRegion {
                start: (base_offset + equals_pos) as u32,
                end: (base_offset + word.len()) as u32,
                style: TokenKind::Assign as u8,
            });
            return;
        }
    }
    // No brackets — emit whole word as Assign
    out.push(HighlightRegion {
        start: base_offset as u32,
        end: (base_offset + word.len()) as u32,
        style: TokenKind::Assign as u8,
    });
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
