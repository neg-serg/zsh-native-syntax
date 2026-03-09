use zsh_native_syntax::scanner::{is_word_break, CharClass, Scanner, CHAR_CLASS};

#[test]
fn test_empty_input() {
    let s = Scanner::new(b"");
    assert!(s.is_at_end());
    assert_eq!(s.peek(), None);
    assert_eq!(s.pos(), 0);
    assert_eq!(s.len(), 0);
}

#[test]
fn test_single_byte() {
    let mut s = Scanner::new(b"a");
    assert_eq!(s.peek(), Some(b'a'));
    assert!(!s.is_at_end());
    s.advance();
    assert!(s.is_at_end());
    assert_eq!(s.peek(), None);
}

#[test]
fn test_peek_advance_sequence() {
    let mut s = Scanner::new(b"abc");
    assert_eq!(s.peek(), Some(b'a'));
    s.advance();
    assert_eq!(s.peek(), Some(b'b'));
    s.advance();
    assert_eq!(s.peek(), Some(b'c'));
    s.advance();
    assert!(s.is_at_end());
}

#[test]
fn test_next() {
    let mut s = Scanner::new(b"xy");
    assert_eq!(s.next(), Some(b'x'));
    assert_eq!(s.next(), Some(b'y'));
    assert_eq!(s.next(), None);
}

#[test]
fn test_peek_ahead() {
    let s = Scanner::new(b"abcd");
    assert_eq!(s.peek_ahead(0), Some(b'a'));
    assert_eq!(s.peek_ahead(1), Some(b'b'));
    assert_eq!(s.peek_ahead(3), Some(b'd'));
    assert_eq!(s.peek_ahead(4), None);
}

#[test]
fn test_slice_from() {
    let mut s = Scanner::new(b"hello world");
    let start = s.pos();
    for _ in 0..5 {
        s.advance();
    }
    assert_eq!(s.slice_from(start), b"hello");
}

#[test]
fn test_skip_whitespace() {
    let mut s = Scanner::new(b"   abc");
    s.skip_whitespace();
    assert_eq!(s.peek(), Some(b'a'));
    assert_eq!(s.pos(), 3);
}

#[test]
fn test_skip_whitespace_tabs() {
    let mut s = Scanner::new(b"\t \tabc");
    s.skip_whitespace();
    assert_eq!(s.peek(), Some(b'a'));
    assert_eq!(s.pos(), 3);
}

#[test]
fn test_skip_whitespace_all() {
    let mut s = Scanner::new(b"   ");
    s.skip_whitespace();
    assert!(s.is_at_end());
}

#[test]
fn test_skip_whitespace_none() {
    let mut s = Scanner::new(b"abc");
    s.skip_whitespace();
    assert_eq!(s.pos(), 0);
}

#[test]
fn test_advance_by() {
    let mut s = Scanner::new(b"abcdef");
    s.advance_by(3);
    assert_eq!(s.peek(), Some(b'd'));
    s.advance_by(100); // should clamp
    assert!(s.is_at_end());
}

#[test]
fn test_remaining() {
    let mut s = Scanner::new(b"hello");
    s.advance_by(2);
    assert_eq!(s.remaining(), b"llo");
}

#[test]
fn test_set_pos() {
    let mut s = Scanner::new(b"abcdef");
    s.set_pos(4);
    assert_eq!(s.peek(), Some(b'e'));
    s.set_pos(100); // clamp to end
    assert!(s.is_at_end());
}

#[test]
fn test_multibyte_utf8() {
    // Scanner works on raw bytes, doesn't interpret UTF-8
    let input = "日本語".as_bytes(); // 9 bytes
    let mut s = Scanner::new(input);
    assert_eq!(s.len(), 9);
    assert_eq!(s.peek(), Some(0xe6)); // first byte of 日
    s.advance_by(3); // skip 日
    assert_eq!(s.peek(), Some(0xe6)); // first byte of 本
}

#[test]
fn test_char_class_table() {
    assert_eq!(CHAR_CLASS[b' ' as usize], CharClass::Whitespace);
    assert_eq!(CHAR_CLASS[b'\t' as usize], CharClass::Whitespace);
    assert_eq!(CHAR_CLASS[b'|' as usize], CharClass::Pipe);
    assert_eq!(CHAR_CLASS[b'&' as usize], CharClass::Amp);
    assert_eq!(CHAR_CLASS[b';' as usize], CharClass::Semi);
    assert_eq!(CHAR_CLASS[b'<' as usize], CharClass::Less);
    assert_eq!(CHAR_CLASS[b'>' as usize], CharClass::Greater);
    assert_eq!(CHAR_CLASS[b'\'' as usize], CharClass::SingleQuote);
    assert_eq!(CHAR_CLASS[b'"' as usize], CharClass::DoubleQuote);
    assert_eq!(CHAR_CLASS[b'$' as usize], CharClass::Dollar);
    assert_eq!(CHAR_CLASS[b'\\' as usize], CharClass::Backslash);
    assert_eq!(CHAR_CLASS[b'`' as usize], CharClass::Backtick);
    assert_eq!(CHAR_CLASS[b'#' as usize], CharClass::Hash);
    assert_eq!(CHAR_CLASS[b'*' as usize], CharClass::Star);
    assert_eq!(CHAR_CLASS[b'?' as usize], CharClass::Question);
    assert_eq!(CHAR_CLASS[b'a' as usize], CharClass::Normal);
    assert_eq!(CHAR_CLASS[b'z' as usize], CharClass::Normal);
    assert_eq!(CHAR_CLASS[b'0' as usize], CharClass::Normal);
}

#[test]
fn test_is_word_break() {
    assert!(is_word_break(b' '));
    assert!(is_word_break(b'\t'));
    assert!(is_word_break(b'|'));
    assert!(is_word_break(b'&'));
    assert!(is_word_break(b';'));
    assert!(is_word_break(b'<'));
    assert!(is_word_break(b'>'));
    assert!(is_word_break(b'('));
    assert!(is_word_break(b')'));
    assert!(is_word_break(b'\n'));
    assert!(!is_word_break(b'a'));
    assert!(!is_word_break(b'/'));
    assert!(!is_word_break(b'-'));
    assert!(!is_word_break(b'_'));
}

#[test]
fn test_boundary_advance_past_end() {
    let mut s = Scanner::new(b"a");
    s.advance();
    s.advance(); // should not panic or go past end
    assert!(s.is_at_end());
    assert_eq!(s.pos(), 1); // stays at len, not beyond
}
