/// Zero-allocation byte scanner for the parser hot path.
/// Operates on raw bytes — never assumes valid UTF-8.
pub struct Scanner<'a> {
    input: &'a [u8],
    pos: usize,
}

impl<'a> Scanner<'a> {
    #[inline(always)]
    pub fn new(input: &'a [u8]) -> Self {
        Scanner { input, pos: 0 }
    }

    /// Current position in the input.
    #[inline(always)]
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// Peek at current byte without advancing.
    #[inline(always)]
    pub fn peek(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    /// Peek at the byte at offset `n` ahead of current position.
    #[inline(always)]
    pub fn peek_ahead(&self, n: usize) -> Option<u8> {
        self.input.get(self.pos + n).copied()
    }

    /// Advance by one byte.
    #[inline(always)]
    pub fn advance(&mut self) {
        if self.pos < self.input.len() {
            self.pos += 1;
        }
    }

    /// Advance by `n` bytes.
    #[inline(always)]
    pub fn advance_by(&mut self, n: usize) {
        self.pos = (self.pos + n).min(self.input.len());
    }

    /// Return true if at end of input.
    #[inline(always)]
    pub fn is_at_end(&self) -> bool {
        self.pos >= self.input.len()
    }

    /// Return a sub-slice from `start` to current position.
    #[inline(always)]
    pub fn slice_from(&self, start: usize) -> &'a [u8] {
        &self.input[start..self.pos]
    }

    /// Remaining bytes from current position.
    #[inline(always)]
    pub fn remaining(&self) -> &'a [u8] {
        &self.input[self.pos..]
    }

    /// Total input length.
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.input.len()
    }

    /// Access the full input slice.
    #[inline(always)]
    pub fn input(&self) -> &'a [u8] {
        self.input
    }

    /// Skip ASCII whitespace (space, tab).
    #[inline(always)]
    pub fn skip_whitespace(&mut self) {
        while let Some(b) = self.peek() {
            if b == b' ' || b == b'\t' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    /// Read the byte at current position and advance.
    #[inline(always)]
    pub fn next(&mut self) -> Option<u8> {
        let b = self.input.get(self.pos).copied();
        if b.is_some() {
            self.pos += 1;
        }
        b
    }

    /// Set position directly (for backtracking).
    #[inline(always)]
    pub fn set_pos(&mut self, pos: usize) {
        self.pos = pos.min(self.input.len());
    }
}

/// Character classification lookup table.
/// Index by byte value to get the character class in O(1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CharClass {
    Normal = 0,
    Whitespace = 1,
    Pipe = 2,       // |
    Amp = 3,        // &
    Semi = 4,       // ;
    Less = 5,       // <
    Greater = 6,    // >
    SingleQuote = 7,
    DoubleQuote = 8,
    Dollar = 9,
    Backslash = 10,
    Backtick = 11,
    Hash = 12,      // #
    Star = 13,      // *
    Question = 14,  // ?
    BracketOpen = 15, // [
    ParenOpen = 16, // (
    ParenClose = 17, // )
    BraceOpen = 18, // {
    BraceClose = 19, // }
    Equals = 20,    // =
    Newline = 21,
    Bang = 22,      // !
    Tilde = 23,     // ~
    Caret = 24,     // ^
}

pub static CHAR_CLASS: [CharClass; 256] = {
    let mut table = [CharClass::Normal; 256];
    table[b' ' as usize] = CharClass::Whitespace;
    table[b'\t' as usize] = CharClass::Whitespace;
    table[b'\n' as usize] = CharClass::Newline;
    table[b'|' as usize] = CharClass::Pipe;
    table[b'&' as usize] = CharClass::Amp;
    table[b';' as usize] = CharClass::Semi;
    table[b'<' as usize] = CharClass::Less;
    table[b'>' as usize] = CharClass::Greater;
    table[b'\'' as usize] = CharClass::SingleQuote;
    table[b'"' as usize] = CharClass::DoubleQuote;
    table[b'$' as usize] = CharClass::Dollar;
    table[b'\\' as usize] = CharClass::Backslash;
    table[b'`' as usize] = CharClass::Backtick;
    table[b'#' as usize] = CharClass::Hash;
    table[b'*' as usize] = CharClass::Star;
    table[b'?' as usize] = CharClass::Question;
    table[b'[' as usize] = CharClass::BracketOpen;
    table[b'(' as usize] = CharClass::ParenOpen;
    table[b')' as usize] = CharClass::ParenClose;
    table[b'{' as usize] = CharClass::BraceOpen;
    table[b'}' as usize] = CharClass::BraceClose;
    table[b'=' as usize] = CharClass::Equals;
    table[b'!' as usize] = CharClass::Bang;
    table[b'~' as usize] = CharClass::Tilde;
    table[b'^' as usize] = CharClass::Caret;
    table
};

/// Quick check: is this byte a word-breaking character?
#[inline(always)]
pub fn is_word_break(b: u8) -> bool {
    matches!(
        CHAR_CLASS[b as usize],
        CharClass::Whitespace
            | CharClass::Pipe
            | CharClass::Amp
            | CharClass::Semi
            | CharClass::Less
            | CharClass::Greater
            | CharClass::ParenOpen
            | CharClass::ParenClose
            | CharClass::Newline
    )
}
