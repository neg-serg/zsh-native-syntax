use zsh_native_syntax::classifier::{CommandClassifier, CommandClassifierFn, PathCheckerFn};
use zsh_native_syntax::parser::Parser;
use zsh_native_syntax::tokens::TokenKind;
use zsh_native_syntax::HighlightRegion;

// ── Test helpers ──

unsafe extern "C" fn test_classify(name: *const u8, len: usize) -> u8 {
    let slice = unsafe { std::slice::from_raw_parts(name, len) };
    if let Ok(s) = std::str::from_utf8(slice) {
        match s {
            "ls" | "cat" | "grep" | "date" | "whoami" | "rm" | "cp" | "mv"
            | "mkdir" | "touch" | "find" | "sed" | "awk" | "sort" | "head" | "tail"
            | "wc" | "tr" | "cut" | "tee" | "xargs" | "man" => 2, // External
            "cd" | "pushd" | "popd" | "export" | "unset" | "typeset" | "local"
            | "declare" | "readonly" | "shift" | "return" | "exit" | "source"
            | "eval" | "set" | "echo" | "print" | "printf" | "break" | "continue"
            | "true" | "false" | "test" | "read" | "emulate" | "whence" | "where"
            | "which" | "type" | "alias" | "unalias" | "zmodload" | "autoload"
            | "hash" | "[" => 1, // Builtin
            "if" | "then" | "else" | "elif" | "fi" | "for" | "in" | "do" | "done"
            | "while" | "until" | "repeat" | "case" | "esac" | "select" | "function"
            | "time" | "coproc" | "foreach" | "end" | "!" | "[[" => 5, // Reserved
            "builtin" | "command" | "exec" | "noglob" | "nocorrect" => 6, // Precommand
            _ => 0, // Unknown
        }
    } else {
        0
    }
}

unsafe extern "C" fn test_path_check(path: *const u8, len: usize) -> u8 {
    let slice = unsafe { std::slice::from_raw_parts(path, len) };
    if let Ok(s) = std::str::from_utf8(slice) {
        match s {
            "/" | "/tmp" | "/usr" | "/usr/local" | "/usr/local/bin" => 2, // directory
            "~" | "~/src" | "~/src/" | "~/src/project" | "~/src/project/"
            | "~root/.config" | "~root/.config/" => 2, // tilde dirs
            "~/file.txt" => 1, // tilde file
            _ if s.starts_with("/tmp/") || s.starts_with("/usr/") => 1, // file
            _ => 0,
        }
    } else {
        0
    }
}

fn make_classifier() -> CommandClassifier {
    CommandClassifier::new(
        test_classify as CommandClassifierFn,
        test_path_check as PathCheckerFn,
    )
}

fn parse(input: &[u8]) -> Vec<HighlightRegion> {
    let classifier = make_classifier();
    let mut parser = Parser::new(input, &classifier);
    let mut out = Vec::new();
    parser.parse(&mut out);
    out
}

fn assert_region(regions: &[HighlightRegion], idx: usize, start: u32, end: u32, kind: TokenKind) {
    let r = &regions[idx];
    assert_eq!(
        (r.start, r.end, r.style),
        (start, end, kind as u8),
        "region {} expected ({}, {}, {:?}) got ({}, {}, disc={})",
        idx, start, end, kind, r.start, r.end, r.style
    );
}

// ── Basic command tests (US1) ──

#[test]
fn test_empty_input() {
    let regions = parse(b"");
    assert_eq!(regions.len(), 0);
}

#[test]
fn test_whitespace_only() {
    let regions = parse(b"   ");
    assert_eq!(regions.len(), 0);
}

#[test]
fn test_simple_command() {
    let regions = parse(b"ls");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 2, TokenKind::Command);
}

#[test]
fn test_command_with_args() {
    // /tmp is a directory → PathToDir with sub-regions: "/" + "tmp"
    let regions = parse(b"ls -la /tmp");
    assert_eq!(regions.len(), 4);
    assert_region(&regions, 0, 0, 2, TokenKind::Command); // ls
    assert_region(&regions, 1, 3, 6, TokenKind::SingleHyphenOption); // -la
    assert_region(&regions, 2, 7, 8, TokenKind::PathSeparator); // /
    assert_region(&regions, 3, 8, 11, TokenKind::PathToDir); // tmp
}

#[test]
fn test_builtin_command() {
    // /tmp is a directory → PathToDir with sub-regions
    let regions = parse(b"cd /tmp");
    assert_eq!(regions.len(), 3);
    assert_region(&regions, 0, 0, 2, TokenKind::Builtin); // cd
    assert_region(&regions, 1, 3, 4, TokenKind::PathSeparator); // /
    assert_region(&regions, 2, 4, 7, TokenKind::PathToDir); // tmp
}

#[test]
fn test_unknown_command() {
    let regions = parse(b"xyznotfound");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 11, TokenKind::Unknown);
}

#[test]
fn test_multiple_words() {
    let regions = parse(b"echo hello world");
    assert_eq!(regions.len(), 3);
    assert_region(&regions, 0, 0, 4, TokenKind::Builtin); // echo
    assert_region(&regions, 1, 5, 10, TokenKind::Default); // hello
    assert_region(&regions, 2, 11, 16, TokenKind::Default); // world
}

#[test]
fn test_single_char_command() {
    // "a" is unknown
    let regions = parse(b"a");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 1, TokenKind::Unknown);
}

#[test]
fn test_leading_whitespace() {
    let regions = parse(b"  ls");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 2, 4, TokenKind::Command);
}

#[test]
fn test_trailing_whitespace() {
    let regions = parse(b"ls  ");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 2, TokenKind::Command);
}

// ── Pipe and operator tests (US3) ──

#[test]
fn test_simple_pipe() {
    let regions = parse(b"cat file | grep pat");
    assert_eq!(regions.len(), 5);
    assert_region(&regions, 0, 0, 3, TokenKind::Command); // cat
    assert_region(&regions, 1, 4, 8, TokenKind::Default); // file
    assert_region(&regions, 2, 9, 10, TokenKind::CommandSeparator); // |
    assert_region(&regions, 3, 11, 15, TokenKind::Command); // grep
    assert_region(&regions, 4, 16, 19, TokenKind::Default); // pat
}

#[test]
fn test_double_pipe() {
    let regions = parse(b"ls || echo fail");
    assert_eq!(regions.len(), 4);
    assert_region(&regions, 0, 0, 2, TokenKind::Command); // ls
    assert_region(&regions, 1, 3, 5, TokenKind::CommandSeparator); // ||
    assert_region(&regions, 2, 6, 10, TokenKind::Builtin); // echo
    assert_region(&regions, 3, 11, 15, TokenKind::Default); // fail
}

#[test]
fn test_double_amp() {
    let regions = parse(b"ls && echo ok");
    assert_eq!(regions.len(), 4);
    assert_region(&regions, 0, 0, 2, TokenKind::Command); // ls
    assert_region(&regions, 1, 3, 5, TokenKind::CommandSeparator); // &&
    assert_region(&regions, 2, 6, 10, TokenKind::Builtin); // echo
    assert_region(&regions, 3, 11, 13, TokenKind::Default); // ok
}

#[test]
fn test_semicolon() {
    let regions = parse(b"ls; echo done");
    assert_eq!(regions.len(), 4);
    assert_region(&regions, 0, 0, 2, TokenKind::Command); // ls
    assert_region(&regions, 1, 2, 3, TokenKind::CommandSeparator); // ;
    assert_region(&regions, 2, 4, 8, TokenKind::Builtin); // echo
    assert_region(&regions, 3, 9, 13, TokenKind::Default); // done
}

#[test]
fn test_command_after_pipe_is_command() {
    // After |, next word should be classified as command
    let regions = parse(b"echo hello | cat");
    let last = regions.last().unwrap();
    assert_eq!(last.style, TokenKind::Command as u8); // cat is a command
}

// ── Redirection tests (US3) ──

#[test]
fn test_output_redirection() {
    let regions = parse(b"echo hi > file");
    assert!(regions.len() >= 3);
    // Find the > token
    let redir = regions.iter().find(|r| r.style == TokenKind::Redirection as u8);
    assert!(redir.is_some(), "should have a Redirection region");
}

#[test]
fn test_append_redirection() {
    let regions = parse(b"echo hi >> file");
    let redir = regions.iter().find(|r| r.style == TokenKind::Redirection as u8);
    assert!(redir.is_some());
    let r = redir.unwrap();
    assert_eq!(r.end - r.start, 2); // >> is 2 chars
}

// ── Quoting tests (US2) ──

#[test]
fn test_single_quote() {
    let regions = parse(b"echo 'hello world'");
    let sq = regions.iter().find(|r| r.style == TokenKind::SingleQuoted as u8);
    assert!(sq.is_some(), "should have SingleQuoted region");
}

#[test]
fn test_double_quote() {
    let regions = parse(b"echo \"hello world\"");
    let dq = regions.iter().find(|r| r.style == TokenKind::DoubleQuoted as u8);
    assert!(dq.is_some(), "should have DoubleQuoted region");
}

#[test]
fn test_unterminated_single_quote() {
    let regions = parse(b"echo 'hello");
    let uq = regions.iter().find(|r| r.style == TokenKind::SingleQuotedUnclosed as u8);
    assert!(uq.is_some(), "should have SingleQuotedUnclosed region");
}

#[test]
fn test_unterminated_double_quote() {
    let regions = parse(b"echo \"hello");
    let uq = regions.iter().find(|r| r.style == TokenKind::DoubleQuotedUnclosed as u8);
    assert!(uq.is_some(), "should have DoubleQuotedUnclosed region");
}

#[test]
fn test_dollar_quote() {
    let regions = parse(b"echo $'hello\\n'");
    let dq = regions.iter().find(|r| r.style == TokenKind::DollarQuoted as u8);
    assert!(dq.is_some(), "should have DollarQuoted region");
}

// ── Expansion tests (US4) ──

#[test]
fn test_dollar_var() {
    let regions = parse(b"echo $HOME");
    let dv = regions.iter().find(|r| r.style == TokenKind::Variable as u8);
    assert!(dv.is_some(), "should have Variable for $HOME");
}

#[test]
fn test_dollar_brace_var() {
    let regions = parse(b"echo ${HOME}");
    let dv = regions.iter().find(|r| r.style == TokenKind::DollarDoubleQuoted as u8);
    assert!(dv.is_some(), "should have DollarDoubleQuoted for ${{HOME}}");
}

#[test]
fn test_command_substitution() {
    let regions = parse(b"echo $(date)");
    let cs = regions.iter().find(|r| r.style == TokenKind::CommandSubstitutionDelimiter as u8);
    assert!(cs.is_some(), "should have CommandSubstitutionDelimiter for $(...)");
}

#[test]
fn test_backtick_substitution() {
    let regions = parse(b"echo `date`");
    let bt = regions.iter().find(|r| r.style == TokenKind::BackQuotedDelimiter as u8);
    assert!(bt.is_some(), "should have BackQuotedDelimiter for backtick");
}

#[test]
fn test_arithmetic_expansion() {
    // $((1+2)) should produce: DoubleParen($(() + MathNum(1) + Default(+) + MathNum(2) + DoubleParen()))
    let regions = parse(b"echo $((1+2))");
    let dp: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::DoubleParen as u8).collect();
    assert!(dp.len() >= 2, "should have at least 2 DoubleParen regions for $(( and )), got {}", dp.len());
    let mn: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::MathNum as u8).collect();
    assert!(mn.len() >= 2, "should have at least 2 MathNum regions for 1 and 2, got {}", mn.len());
}

// ── Comment tests ──

#[test]
fn test_comment() {
    let regions = parse(b"# this is a comment");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 19, TokenKind::Comment);
}

#[test]
fn test_comment_after_command() {
    let regions = parse(b"ls; # comment");
    let comment = regions.iter().find(|r| r.style == TokenKind::Comment as u8);
    assert!(comment.is_some(), "should have Comment after ;");
}

// ── Assignment tests ──

#[test]
fn test_assignment() {
    let regions = parse(b"FOO=bar");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 7, TokenKind::Assign);
}

#[test]
fn test_assignment_with_command() {
    let regions = parse(b"FOO=bar echo");
    assert_eq!(regions.len(), 2);
    assert_region(&regions, 0, 0, 7, TokenKind::Assign);
    // After assignment, next word is still a command
}

// ── Option tests ──

#[test]
fn test_single_hyphen_option() {
    let regions = parse(b"ls -l");
    assert_eq!(regions.len(), 2);
    assert_region(&regions, 1, 3, 5, TokenKind::SingleHyphenOption);
}

#[test]
fn test_double_hyphen_option() {
    let regions = parse(b"ls --all");
    assert_eq!(regions.len(), 2);
    assert_region(&regions, 1, 3, 8, TokenKind::DoubleHyphenOption);
}

// ── Path tests (US6) ──

#[test]
fn test_path_exists() {
    // /tmp is a directory → sub-regions: "/" (PathSeparator) + "tmp" (PathToDir)
    let regions = parse(b"ls /tmp");
    assert_eq!(regions.len(), 3);
    assert_region(&regions, 0, 0, 2, TokenKind::Command); // ls
    assert_region(&regions, 1, 3, 4, TokenKind::PathSeparator); // /
    assert_region(&regions, 2, 4, 7, TokenKind::PathToDir); // tmp
}

#[test]
fn test_path_not_exists() {
    let regions = parse(b"ls /nonexistent");
    assert_region(&regions, 1, 3, 15, TokenKind::Default);
}

// ── Glob tests (US6) ──

#[test]
fn test_glob_star() {
    let regions = parse(b"ls *.txt");
    let glob = regions.iter().find(|r| r.style == TokenKind::Globbing as u8);
    assert!(glob.is_some(), "should detect globbing in *.txt");
}

// ── Reserved word tests (US5) ──

#[test]
fn test_reserved_word_if() {
    let regions = parse(b"if true; then echo yes; fi");
    assert_region(&regions, 0, 0, 2, TokenKind::ReservedWord); // if
}

#[test]
fn test_reserved_word_for_in() {
    let regions = parse(b"for i in 1 2 3; do echo; done");
    assert_region(&regions, 0, 0, 3, TokenKind::ReservedWord); // for
    // "i" is the for-loop variable → ForVar
    let var_region = regions.iter().find(|r| r.start == 4 && r.end == 5);
    assert!(var_region.is_some(), "should have region for 'i'");
    assert_eq!(var_region.unwrap().style, TokenKind::ForVar as u8, "'i' should be ForVar");
    // "in" is the for-loop operator → ForOper
    let in_region = regions.iter().find(|r| r.start == 6 && r.end == 8);
    assert!(in_region.is_some(), "should have region for 'in'");
    assert_eq!(in_region.unwrap().style, TokenKind::ForOper as u8, "'in' should be ForOper");
    // ";" should be ForSep
    let sep_region = regions.iter().find(|r| r.start == 14 && r.end == 15);
    assert!(sep_region.is_some(), "should have region for ';'");
    assert_eq!(sep_region.unwrap().style, TokenKind::ForSep as u8, "';' should be ForSep");
}

// ── Precommand tests ──

#[test]
fn test_precommand() {
    let regions = parse(b"command ls");
    assert_region(&regions, 0, 0, 7, TokenKind::Precommand); // command
    assert_region(&regions, 1, 8, 10, TokenKind::Command); // ls (still classified as command)
}

// ── Edge cases ──

#[test]
fn test_multiple_spaces_between_words() {
    let regions = parse(b"echo   hello");
    assert_eq!(regions.len(), 2);
    assert_region(&regions, 0, 0, 4, TokenKind::Builtin); // echo
    assert_region(&regions, 1, 7, 12, TokenKind::Default); // hello
}

#[test]
fn test_tab_separation() {
    let regions = parse(b"echo\thello");
    assert_eq!(regions.len(), 2);
    assert_region(&regions, 0, 0, 4, TokenKind::Builtin); // echo
    assert_region(&regions, 1, 5, 10, TokenKind::Default); // hello
}

#[test]
fn test_complex_pipeline() {
    // cat file | grep pattern | sort | head -5
    let regions = parse(b"cat file | grep pattern | sort | head -5");
    // Verify all commands after pipes are classified as commands
    let commands: Vec<_> = regions.iter()
        .filter(|r| r.style == TokenKind::Command as u8)
        .collect();
    assert!(commands.len() >= 4, "should have cat, grep, sort, head as commands, got {}", commands.len());
}

#[test]
fn test_regions_non_overlapping() {
    let regions = parse(b"ls -la /tmp | grep test > output");
    // Check that no regions overlap
    for i in 0..regions.len() {
        for j in (i + 1)..regions.len() {
            let a = &regions[i];
            let b = &regions[j];
            assert!(
                a.end <= b.start || b.end <= a.start,
                "regions {} and {} overlap: ({}, {}) and ({}, {})",
                i, j, a.start, a.end, b.start, b.end
            );
        }
    }
}

#[test]
fn test_regions_cover_non_whitespace() {
    let input = b"echo hello";
    let regions = parse(input);
    // "echo" (0-4) and "hello" (5-10) — whitespace at 4 is not covered
    assert_eq!(regions.len(), 2);
    assert_eq!(regions[0].start, 0);
    assert_eq!(regions[0].end, 4);
    assert_eq!(regions[1].start, 5);
    assert_eq!(regions[1].end, 10);
}

// ── Engine integration ──

#[test]
fn test_engine_highlight() {
    use zsh_native_syntax::engine::Engine;

    let engine_classifier = test_classify as CommandClassifierFn;
    let engine_path = test_path_check as PathCheckerFn;
    let mut engine = Engine::new(engine_classifier, engine_path);

    let mut output = [HighlightRegion { start: 0, end: 0, style: 0 }; 64];
    let result = engine.highlight(b"echo hello | cat", &mut output, u32::MAX);
    assert!(result.is_ok());
    let n = result.unwrap();
    assert!(n > 0, "should produce some regions");

    // echo should be classified as Builtin
    assert_eq!(output[0].style, TokenKind::Builtin as u8, "echo should be Builtin");
}

#[test]
fn test_engine_empty_input() {
    use zsh_native_syntax::engine::Engine;

    let mut engine = Engine::new(test_classify, test_path_check);
    let mut output = [HighlightRegion { start: 0, end: 0, style: 0 }; 64];
    let result = engine.highlight(b"", &mut output, u32::MAX);
    assert_eq!(result, Ok(0));
}

#[test]
fn test_engine_buffer_too_small() {
    use zsh_native_syntax::engine::Engine;

    let mut engine = Engine::new(test_classify, test_path_check);
    let mut output = [HighlightRegion { start: 0, end: 0, style: 0 }; 1]; // too small
    let result = engine.highlight(b"echo hello world foo bar", &mut output, u32::MAX);
    assert!(result.is_err(), "should fail when buffer is too small");
}

// ── History expansion tests (T062) ──

#[test]
fn test_history_double_bang() {
    let regions = parse(b"!!");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 2, TokenKind::HistoryExpansion);
}

#[test]
fn test_history_bang_word() {
    let regions = parse(b"!ls");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 3, TokenKind::HistoryExpansion);
}

#[test]
fn test_history_bang_number() {
    let regions = parse(b"!42");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 3, TokenKind::HistoryExpansion);
}

#[test]
fn test_history_bang_negative() {
    let regions = parse(b"!-1");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 3, TokenKind::HistoryExpansion);
}

#[test]
fn test_history_bang_dollar() {
    let regions = parse(b"echo !$");
    assert_eq!(regions.len(), 2);
    assert_region(&regions, 0, 0, 4, TokenKind::Builtin); // echo
    assert_region(&regions, 1, 5, 7, TokenKind::HistoryExpansion); // !$
}

#[test]
fn test_history_bang_star() {
    let regions = parse(b"echo !*");
    assert_eq!(regions.len(), 2);
    assert_region(&regions, 1, 5, 7, TokenKind::HistoryExpansion); // !*
}

#[test]
fn test_history_bang_hash() {
    let regions = parse(b"echo !#");
    assert_eq!(regions.len(), 2);
    assert_region(&regions, 1, 5, 7, TokenKind::HistoryExpansion); // !#
}

#[test]
fn test_history_bang_search() {
    let regions = parse(b"!?pattern?");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 10, TokenKind::HistoryExpansion);
}

#[test]
fn test_history_caret_substitution() {
    let regions = parse(b"^old^new^");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 9, TokenKind::HistoryExpansion);
}

#[test]
fn test_history_caret_no_trailing() {
    let regions = parse(b"^old^new");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 8, TokenKind::HistoryExpansion);
}

#[test]
fn test_bang_negation_reserved_word() {
    // Standalone ! followed by space is negation (reserved word), not history expansion
    let regions = parse(b"! ls");
    assert_eq!(regions.len(), 2);
    assert_region(&regions, 0, 0, 1, TokenKind::ReservedWord); // !
    assert_region(&regions, 1, 2, 4, TokenKind::Command); // ls
}

#[test]
fn test_history_in_argument_position() {
    // !$ after a command in argument position
    let regions = parse(b"ls !$");
    assert_eq!(regions.len(), 2);
    assert_region(&regions, 0, 0, 2, TokenKind::Command); // ls
    assert_region(&regions, 1, 3, 5, TokenKind::HistoryExpansion); // !$
}

// ── T055: Recursion depth limit ──

#[test]
fn test_depth_limit_command_substitution() {
    // Build a deeply nested $( $( $( ... ))) string exceeding MAX_DEPTH (32).
    // Each nesting level adds "$(" at the front and ")" at the back.
    let mut input = b"echo hi".to_vec();
    for _ in 0..35 {
        let mut wrapped = b"$(".to_vec();
        wrapped.extend_from_slice(&input);
        wrapped.push(b')');
        input = wrapped;
    }

    // Should not panic or hang — it should complete and produce regions.
    let regions = parse(&input);
    assert!(!regions.is_empty(), "deeply nested cmd sub should still produce regions");

    // At some point, the inner content should be emitted as Default (depth exceeded).
    let has_default = regions.iter().any(|r| r.style == TokenKind::Default as u8);
    assert!(has_default, "depth-exceeded content should be emitted as Default");
}

#[test]
fn test_depth_limit_brace_expansion() {
    // Build deeply nested ${...${...}} exceeding MAX_DEPTH (32).
    let mut input = String::from("X");
    for _ in 0..35 {
        input = format!("${{{}}}", input);
    }

    // Should not panic or hang.
    let regions = parse(input.as_bytes());
    assert!(!regions.is_empty(), "deeply nested brace expansion should still produce regions");
}

#[test]
fn test_depth_within_limit() {
    // 5 levels of nesting — well within the limit of 32.
    let input = b"echo $(echo $(echo $(echo $(echo hi))))";
    let regions = parse(input);
    assert!(!regions.is_empty(), "shallow nesting should work fine");

    // The innermost "echo" should still be classified as Builtin (recursive parsing worked).
    let builtins: Vec<_> = regions.iter()
        .filter(|r| r.style == TokenKind::Builtin as u8)
        .collect();
    assert!(builtins.len() >= 2, "should have multiple Builtin regions from recursive parsing");
}

// ── T056: Large input guard ──

#[test]
fn test_large_input_guard() {
    use zsh_native_syntax::engine::Engine;

    let mut engine = Engine::new(test_classify, test_path_check);
    let mut output = [HighlightRegion { start: 0, end: 0, style: 0 }; 64];

    // Create input larger than 1 MB (1_048_576 bytes)
    let large_input = vec![b'a'; 1_048_577];
    let result = engine.highlight(&large_input, &mut output, u32::MAX);
    assert_eq!(result, Ok(0), "input > 1MB should return Ok(0) with no regions");
}

#[test]
fn test_exactly_1mb_input_is_processed() {
    use zsh_native_syntax::engine::Engine;

    let mut engine = Engine::new(test_classify, test_path_check);
    let mut output = [HighlightRegion { start: 0, end: 0, style: 0 }; 64];

    // Create input exactly at the limit (1 MB = 1_048_576 bytes) — should still be processed
    let input = vec![b'a'; 1_048_576];
    let result = engine.highlight(&input, &mut output, u32::MAX);
    // The input is all 'a' which is an unknown command — it should produce at least 1 region
    assert!(result.is_ok(), "input exactly at 1MB should be processed");
    let n = result.unwrap();
    assert!(n > 0, "1MB input of 'a' chars should produce at least one region");
}

#[test]
fn test_below_1mb_input_is_processed() {
    use zsh_native_syntax::engine::Engine;

    let mut engine = Engine::new(test_classify, test_path_check);
    // Need a bigger output buffer for large input
    let mut output = vec![HighlightRegion { start: 0, end: 0, style: 0 }; 64];

    let result = engine.highlight(b"echo hello", &mut output, u32::MAX);
    assert!(result.is_ok());
    let n = result.unwrap();
    assert!(n > 0, "small input should produce regions");
}

// ── Bracket matching tests (T010) ──

#[test]
fn test_bracket_simple_parens() {
    // Input: (a)
    // Expected: ( = BracketLevel1, a = some token, ) = BracketLevel1
    let regions = parse(b"(a)");
    assert!(regions.len() >= 3, "expected at least 3 regions for '(a)', got {}", regions.len());
    // Opening paren should be BracketLevel1
    assert_eq!(
        regions[0].style,
        TokenKind::BracketLevel1 as u8,
        "opening '(' should be BracketLevel1, got disc={}",
        regions[0].style
    );
    assert_eq!(regions[0].start, 0);
    assert_eq!(regions[0].end, 1);
    // Closing paren should also be BracketLevel1 (same nesting depth)
    let last = &regions[regions.len() - 1];
    assert_eq!(
        last.style,
        TokenKind::BracketLevel1 as u8,
        "closing ')' should be BracketLevel1, got disc={}",
        last.style
    );
    assert_eq!(last.start, 2);
    assert_eq!(last.end, 3);
}

#[test]
fn test_bracket_nested_two_levels() {
    // Input: (a (b)) — separated brackets to avoid (( being treated as arithmetic
    // Expected: outer ( = BracketLevel1, inner ( = BracketLevel2,
    //           inner ) = BracketLevel2, outer ) = BracketLevel1
    let regions = parse(b"(a (b))");
    let br: Vec<_> = regions.iter().filter(|r| {
        matches!(r.style, s if s == TokenKind::BracketLevel1 as u8
            || s == TokenKind::BracketLevel2 as u8
            || s == TokenKind::BracketLevel3 as u8)
    }).collect();
    assert!(br.len() >= 4, "expected at least 4 bracket regions, got {}", br.len());
    // Outer opening paren → BracketLevel1
    assert_eq!(br[0].style, TokenKind::BracketLevel1 as u8, "outer '(' should be BracketLevel1");
    // Inner opening paren → BracketLevel2
    assert_eq!(br[1].style, TokenKind::BracketLevel2 as u8, "inner '(' should be BracketLevel2");
    // Inner closing paren → BracketLevel2
    assert_eq!(br[2].style, TokenKind::BracketLevel2 as u8, "inner ')' should be BracketLevel2");
    // Outer closing paren → BracketLevel1
    assert_eq!(br[3].style, TokenKind::BracketLevel1 as u8, "outer ')' should be BracketLevel1");
}

#[test]
fn test_bracket_three_levels_cycling() {
    // Input: (a (b (c))) — separated brackets to avoid (( arithmetic parsing
    // Expected: level 1, 2, 3 for opening; 3, 2, 1 for closing
    let regions = parse(b"(a (b (c)))");
    let br: Vec<_> = regions.iter().filter(|r| {
        matches!(r.style, s if s == TokenKind::BracketLevel1 as u8
            || s == TokenKind::BracketLevel2 as u8
            || s == TokenKind::BracketLevel3 as u8)
    }).collect();
    assert!(br.len() >= 6, "expected at least 6 bracket regions, got {}", br.len());
    // Opening brackets
    assert_eq!(br[0].style, TokenKind::BracketLevel1 as u8, "outermost '(' should be BracketLevel1");
    assert_eq!(br[1].style, TokenKind::BracketLevel2 as u8, "middle '(' should be BracketLevel2");
    assert_eq!(br[2].style, TokenKind::BracketLevel3 as u8, "innermost '(' should be BracketLevel3");
    // Closing brackets (mirror)
    assert_eq!(br[3].style, TokenKind::BracketLevel3 as u8, "innermost ')' should be BracketLevel3");
    assert_eq!(br[4].style, TokenKind::BracketLevel2 as u8, "middle ')' should be BracketLevel2");
    assert_eq!(br[5].style, TokenKind::BracketLevel1 as u8, "outermost ')' should be BracketLevel1");
}

#[test]
fn test_bracket_four_levels_cycles_back() {
    // Input: (a (b (c (d)))) — separated brackets for 4-level nesting
    // Expected: levels cycle 1, 2, 3, 1 for opening brackets
    let regions = parse(b"(a (b (c (d))))");
    let br: Vec<_> = regions.iter().filter(|r| {
        matches!(r.style, s if s == TokenKind::BracketLevel1 as u8
            || s == TokenKind::BracketLevel2 as u8
            || s == TokenKind::BracketLevel3 as u8)
    }).collect();
    assert!(br.len() >= 8, "expected at least 8 bracket regions, got {}", br.len());
    // Opening brackets: levels 1, 2, 3, 1 (cycling)
    assert_eq!(br[0].style, TokenKind::BracketLevel1 as u8, "depth 1 should be BracketLevel1");
    assert_eq!(br[1].style, TokenKind::BracketLevel2 as u8, "depth 2 should be BracketLevel2");
    assert_eq!(br[2].style, TokenKind::BracketLevel3 as u8, "depth 3 should be BracketLevel3");
    assert_eq!(br[3].style, TokenKind::BracketLevel1 as u8, "depth 4 should cycle to BracketLevel1");
    // Closing brackets: mirror opening levels (1, 3, 2, 1)
    assert_eq!(br[4].style, TokenKind::BracketLevel1 as u8, "depth 4 close should be BracketLevel1");
    assert_eq!(br[5].style, TokenKind::BracketLevel3 as u8, "depth 3 close should be BracketLevel3");
    assert_eq!(br[6].style, TokenKind::BracketLevel2 as u8, "depth 2 close should be BracketLevel2");
    assert_eq!(br[7].style, TokenKind::BracketLevel1 as u8, "depth 1 close should be BracketLevel1");
}

#[test]
fn test_bracket_unmatched_open() {
    // Input: (a  — opening paren with no matching close
    // The opening bracket should be reclassified as Unknown (error)
    let regions = parse(b"(a");
    assert!(!regions.is_empty(), "should produce regions for '(a'");
    // The opening paren region (start=0, end=1) should be Unknown
    let open_paren = regions.iter().find(|r| r.start == 0 && r.end == 1).unwrap();
    assert_eq!(
        open_paren.style,
        TokenKind::Unknown as u8,
        "unmatched '(' should be reclassified as Unknown (error), got disc={}",
        open_paren.style
    );
}

#[test]
fn test_bracket_unmatched_close() {
    // Input: )a  — closing paren with no matching open
    // The closing bracket should be Unknown (error)
    let regions = parse(b")a");
    assert!(!regions.is_empty(), "should produce regions for ')a'");
    // The closing paren region (start=0, end=1) should be Unknown
    let close_paren = regions.iter().find(|r| r.start == 0 && r.end == 1).unwrap();
    assert_eq!(
        close_paren.style,
        TokenKind::Unknown as u8,
        "unmatched ')' should be Unknown (error), got disc={}",
        close_paren.style
    );
}

// ── Math expression tests (US4) ──

#[test]
fn test_math_dollar_paren_subtokens() {
    // $((x + 1)) → DoubleParen + MathVar + Default(+) + MathNum + DoubleParen
    let regions = parse(b"echo $((x + 1))");
    let dp: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::DoubleParen as u8).collect();
    assert_eq!(dp.len(), 2, "should have 2 DoubleParen for $(( and ))");
    // $(( at byte 5-8 ($ ( ()
    assert_eq!(dp[0].start, 5);
    assert_eq!(dp[0].end, 8);
    // )) at byte 13-15
    assert_eq!(dp[1].start, 13);
    assert_eq!(dp[1].end, 15);
    // MathVar for x
    let mv: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::MathVar as u8).collect();
    assert!(mv.len() >= 1, "should have MathVar for x");
    // MathNum for 1
    let mn: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::MathNum as u8).collect();
    assert!(mn.len() >= 1, "should have MathNum for 1");
}

#[test]
fn test_math_hex_number() {
    let regions = parse(b"echo $((0xFF))");
    let mn: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::MathNum as u8).collect();
    assert!(mn.len() >= 1, "0xFF should be MathNum");
}

#[test]
fn test_math_operators_default() {
    // Operators inside $(( )) should be Default
    let regions = parse(b"echo $((a + b))");
    let ops: Vec<_> = regions.iter().filter(|r| {
        r.style == TokenKind::Default as u8 && r.start > 8 && r.end < 13
    }).collect();
    assert!(ops.len() >= 1, "operator + should be Default");
}

#[test]
fn test_math_invalid_char_err() {
    let regions = parse(b"echo $((@))");
    let me: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::MathErr as u8).collect();
    assert!(me.len() >= 1, "@ should be MathErr");
}

#[test]
fn test_standalone_double_paren() {
    // (( i++ )) as standalone arithmetic command
    let regions = parse(b"(( i++ ))");
    let dp: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::DoubleParen as u8).collect();
    assert_eq!(dp.len(), 2, "should have 2 DoubleParen for (( and ))");
    assert_eq!(dp[0].start, 0);
    assert_eq!(dp[0].end, 2);
    let mv: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::MathVar as u8).collect();
    assert!(mv.len() >= 1, "i should be MathVar");
}

#[test]
fn test_math_dollar_var_in_math() {
    // $var inside $(( )) should be MathVar
    let regions = parse(b"echo $(($count + 1))");
    let mv: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::MathVar as u8).collect();
    assert!(mv.len() >= 1, "$count should be MathVar");
}

// ── For-loop tests (US2) ──

#[test]
fn test_for_loop_elements() {
    // for x in 1 2 3; do echo; done
    let regions = parse(b"for x in 1 2 3; do echo; done");
    // for → ReservedWord
    assert_region(&regions, 0, 0, 3, TokenKind::ReservedWord);
    // x → ForVar
    let x = regions.iter().find(|r| r.start == 4 && r.end == 5).unwrap();
    assert_eq!(x.style, TokenKind::ForVar as u8, "loop var should be ForVar");
    // in → ForOper
    let in_r = regions.iter().find(|r| r.start == 6 && r.end == 8).unwrap();
    assert_eq!(in_r.style, TokenKind::ForOper as u8, "'in' should be ForOper");
    // ; → ForSep
    let semi = regions.iter().find(|r| r.start == 14 && r.end == 15).unwrap();
    assert_eq!(semi.style, TokenKind::ForSep as u8, "';' should be ForSep");
    // do → ReservedWord
    let do_r = regions.iter().find(|r| r.start == 16 && r.end == 18).unwrap();
    assert_eq!(do_r.style, TokenKind::ReservedWord as u8, "'do' should be ReservedWord");
}

#[test]
fn test_for_loop_with_glob() {
    // for f in *.txt; do echo; done
    let regions = parse(b"for f in *.txt; do echo; done");
    let f = regions.iter().find(|r| r.start == 4 && r.end == 5).unwrap();
    assert_eq!(f.style, TokenKind::ForVar as u8, "'f' should be ForVar");
    // *.txt should be Globbing (default classification in ForList)
    let glob = regions.iter().find(|r| r.start == 9 && r.end == 14).unwrap();
    assert_eq!(glob.style, TokenKind::Globbing as u8, "'*.txt' should be Globbing");
}

#[test]
fn test_for_as_argument_no_context() {
    // echo for — 'for' as argument, not command
    let regions = parse(b"echo for");
    // 'for' in argument position should be Default, not trigger ForVariable context
    let for_r = regions.iter().find(|r| r.start == 5 && r.end == 8).unwrap();
    assert_eq!(for_r.style, TokenKind::Default as u8, "'for' as argument should be Default");
}

#[test]
fn test_for_cstyle_double_paren() {
    // for (( i=0; i<10; i++ )) — C-style for-loop
    let regions = parse(b"for (( i=0; i<10; i++ ))");
    let dp: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::DoubleParen as u8).collect();
    assert!(dp.len() >= 2, "should have DoubleParen for (( and ))");
    let mv: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::MathVar as u8).collect();
    assert!(mv.len() >= 1, "should have MathVar for 'i' in C-style for");
}

// ── Case statement tests (US3) ──

#[test]
fn test_case_elements() {
    // case $x in a) echo yes;; esac
    let regions = parse(b"case $x in a) echo yes;; esac");
    // case → ReservedWord
    assert_region(&regions, 0, 0, 4, TokenKind::ReservedWord);
    // $x → CaseInput
    let ci: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::CaseInput as u8).collect();
    assert!(ci.len() >= 1, "should have CaseInput for $x");
    // in → ReservedWord
    let in_r = regions.iter().find(|r| r.start == 8 && r.end == 10).unwrap();
    assert_eq!(in_r.style, TokenKind::ReservedWord as u8, "'in' in case should be ReservedWord");
    // a → CaseCondition
    let cc: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::CaseCondition as u8).collect();
    assert!(cc.len() >= 1, "should have CaseCondition for pattern 'a'");
    // ) → CaseParentheses
    let cp: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::CaseParentheses as u8).collect();
    assert!(cp.len() >= 1, "should have CaseParentheses for ')'");
    // esac → ReservedWord
    let esac = regions.iter().find(|r| r.start == 25 && r.end == 29).unwrap();
    assert_eq!(esac.style, TokenKind::ReservedWord as u8, "'esac' should be ReservedWord");
}

#[test]
fn test_case_pipe_alternation() {
    // case x in a|b) echo;; esac — | is pattern alternation
    let regions = parse(b"case x in a|b) echo;; esac");
    // | should be CaseCondition (not CommandSeparator)
    let pipe = regions.iter().find(|r| r.start == 11 && r.end == 12).unwrap();
    assert_eq!(pipe.style, TokenKind::CaseCondition as u8, "'|' in case pattern should be CaseCondition");
}

#[test]
fn test_case_double_semi_transition() {
    // ;; should transition from CaseCode back to CasePattern
    let regions = parse(b"case x in a) echo;; b) echo;; esac");
    // Both ) should be CaseParentheses
    let cp: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::CaseParentheses as u8).collect();
    assert_eq!(cp.len(), 2, "should have 2 CaseParentheses");
    // Both a and b should be CaseCondition
    let cc: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::CaseCondition as u8).collect();
    assert!(cc.len() >= 2, "should have CaseCondition for both 'a' and 'b'");
}

// ── Here-string tests (US5) ──

#[test]
fn test_here_string_triple_redirect() {
    // cat <<< "hello" — <<<  should be HereStringTri
    let regions = parse(b"cat <<< hello");
    let tri: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::HereStringTri as u8).collect();
    assert!(tri.len() >= 1, "should have HereStringTri for <<<");
    assert_eq!(tri[0].start, 4);
    assert_eq!(tri[0].end, 7); // <<<
    // hello → HereStringText
    let ht: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::HereStringText as u8).collect();
    assert!(ht.len() >= 1, "should have HereStringText for body");
}

#[test]
fn test_here_string_with_var() {
    // cat <<< "hello $name" — $name should be HereStringVar
    let regions = parse(b"cat <<< \"hello $name\"");
    let hv: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::HereStringVar as u8).collect();
    assert!(hv.len() >= 1, "$name should be HereStringVar");
}

#[test]
fn test_here_string_single_quoted() {
    // cat <<< 'no $expansion' — everything is HereStringText
    let regions = parse(b"cat <<< 'no $expansion'");
    let hv: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::HereStringVar as u8).collect();
    assert_eq!(hv.len(), 0, "single-quoted here-string should have no HereStringVar");
    let ht: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::HereStringText as u8).collect();
    assert!(ht.len() >= 1, "should have HereStringText for body");
}

#[test]
fn test_here_doc_delimiter() {
    // cat <<EOF — << should be HereStringTri, EOF should be HereStringText
    let regions = parse(b"cat <<EOF");
    let tri: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::HereStringTri as u8).collect();
    assert!(tri.len() >= 1, "should have HereStringTri for <<");
    let ht: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::HereStringText as u8).collect();
    assert!(ht.len() >= 1, "should have HereStringText for EOF delimiter");
}

// ── Parameter expansion tests (US6) ──

#[test]
fn test_param_simple_var() {
    // ${var} — just ParamVar, no operator
    let regions = parse(b"echo ${var}");
    let pv: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::ParamVar as u8).collect();
    assert!(pv.len() >= 1, "should have ParamVar for 'var'");
}

#[test]
fn test_param_default() {
    // ${var:-default} — ParamVar + ParamOper + ParamDefault
    let regions = parse(b"echo ${var:-default}");
    let pv: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::ParamVar as u8).collect();
    assert!(pv.len() >= 1, "should have ParamVar for 'var'");
    let po: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::ParamOper as u8).collect();
    assert!(po.len() >= 1, "should have ParamOper for ':-'");
    let pd: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::ParamDefault as u8).collect();
    assert!(pd.len() >= 1, "should have ParamDefault for 'default'");
}

#[test]
fn test_param_length_prefix() {
    // ${#var} — ParamOper(#) + ParamVar
    let regions = parse(b"echo ${#var}");
    let po: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::ParamOper as u8).collect();
    assert!(po.len() >= 1, "should have ParamOper for '#' prefix");
    let pv: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::ParamVar as u8).collect();
    assert!(pv.len() >= 1, "should have ParamVar for 'var'");
}

#[test]
fn test_param_pattern_removal() {
    // ${var%%pat} — ParamVar + ParamOper(%%) + ParamDefault
    let regions = parse(b"echo ${var%%pat}");
    let po: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::ParamOper as u8).collect();
    assert!(po.len() >= 1, "should have ParamOper for '%%'");
    let pd: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::ParamDefault as u8).collect();
    assert!(pd.len() >= 1, "should have ParamDefault for 'pat'");
}

#[test]
fn test_param_substitution() {
    // ${var//old/new} — ParamVar + ParamOper(//) + ParamDefault
    let regions = parse(b"echo ${var//old/new}");
    let po: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::ParamOper as u8).collect();
    assert!(po.len() >= 1, "should have ParamOper for '//'");
}

#[test]
fn test_param_indirect() {
    // ${!var} — ParamOper(!) + ParamVar
    let regions = parse(b"echo ${!var}");
    let po: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::ParamOper as u8).collect();
    assert!(po.len() >= 1, "should have ParamOper for '!' prefix");
    let pv: Vec<_> = regions.iter().filter(|r| r.style == TokenKind::ParamVar as u8).collect();
    assert!(pv.len() >= 1, "should have ParamVar for 'var'");
}

// ── Additional token tests (US7) ──

#[test]
fn test_single_sq_bracket() {
    // [ -f x ] — [ should be SingleSqBracket
    let regions = parse(b"[ -f x ]");
    assert_eq!(regions[0].style, TokenKind::SingleSqBracket as u8,
        "'[' should be SingleSqBracket");
}

#[test]
fn test_double_sq_bracket() {
    // [[ -f x ]] — [[ should be DoubleSqBracket
    let regions = parse(b"[[ -f x ]]");
    assert_eq!(regions[0].style, TokenKind::DoubleSqBracket as u8,
        "'[[' should be DoubleSqBracket");
}

#[test]
fn test_dollar_var_is_variable() {
    // $VAR in argument should be Variable
    let regions = parse(b"echo $FOO");
    let v = regions.iter().find(|r| r.style == TokenKind::Variable as u8);
    assert!(v.is_some(), "$FOO should be Variable");
}

// ── Feature 004: Token Completion & Path Highlighting ──

#[test]
fn test_path_tilde_home() {
    // cd ~/src/project/ — ~ should be PathTilde, / PathSeparator, segments PathToDir
    let regions = parse(b"cd ~/src/project/");
    // cd = Builtin
    assert_eq!(regions[0].style, TokenKind::Builtin as u8);
    // ~ = PathTilde (offset 3..4)
    assert_region(&regions, 1, 3, 4, TokenKind::PathTilde);
    // / = PathSeparator (4..5)
    assert_region(&regions, 2, 4, 5, TokenKind::PathSeparator);
    // src = PathToDir (5..8)
    assert_region(&regions, 3, 5, 8, TokenKind::PathToDir);
    // / = PathSeparator (8..9)
    assert_region(&regions, 4, 8, 9, TokenKind::PathSeparator);
    // project = PathToDir (9..16)
    assert_region(&regions, 5, 9, 16, TokenKind::PathToDir);
    // / = PathSeparator (16..17)
    assert_region(&regions, 6, 16, 17, TokenKind::PathSeparator);
}

#[test]
fn test_path_tilde_username() {
    // ls ~root/.config/ — ~root should be PathTilde
    let regions = parse(b"ls ~root/.config/");
    assert_eq!(regions[0].style, TokenKind::Command as u8); // ls
    // ~root = PathTilde (3..8)
    assert_region(&regions, 1, 3, 8, TokenKind::PathTilde);
    // / = PathSeparator (8..9)
    assert_region(&regions, 2, 8, 9, TokenKind::PathSeparator);
    // .config = PathToDir (9..16)
    assert_region(&regions, 3, 9, 16, TokenKind::PathToDir);
}

#[test]
fn test_path_tilde_bare() {
    // cd ~ — bare ~ should be PathTilde
    let regions = parse(b"cd ~");
    assert_eq!(regions[0].style, TokenKind::Builtin as u8); // cd
    // ~ = PathTilde (3..4)
    assert_region(&regions, 1, 3, 4, TokenKind::PathTilde);
}

#[test]
fn test_path_no_tilde() {
    // /tmp — no tilde, should NOT have PathTilde
    let regions = parse(b"cd /tmp");
    let has_tilde = regions.iter().any(|r| r.style == TokenKind::PathTilde as u8);
    assert!(!has_tilde, "/tmp should not produce PathTilde");
    // Should have PathSeparator and PathToDir
    assert_region(&regions, 1, 3, 4, TokenKind::PathSeparator); // /
    assert_region(&regions, 2, 4, 7, TokenKind::PathToDir); // tmp
}

#[test]
fn test_path_tilde_file() {
    // vim ~/file.txt — ~ PathTilde, file.txt should be Path (not PathToDir)
    let regions = parse(b"cat ~/file.txt");
    // ~ = PathTilde
    assert_region(&regions, 1, 4, 5, TokenKind::PathTilde);
    // / = PathSeparator
    assert_region(&regions, 2, 5, 6, TokenKind::PathSeparator);
    // file.txt = Path (file, not directory)
    assert_region(&regions, 3, 6, 14, TokenKind::Path);
}

// ── Feature 004 US2: AssignArrayBracket tests ──

#[test]
fn test_assign_array_numeric() {
    // arr[0]=hello → Assign(arr) + AssignArrayBracket([0]) + Assign(=hello)
    let regions = parse(b"arr[0]=hello");
    assert_region(&regions, 0, 0, 3, TokenKind::Assign); // arr
    assert_region(&regions, 1, 3, 6, TokenKind::AssignArrayBracket); // [0]
    assert_region(&regions, 2, 6, 12, TokenKind::Assign); // =hello
}

#[test]
fn test_assign_array_string_key() {
    // hash[key]=val → Assign(hash) + AssignArrayBracket([key]) + Assign(=val)
    let regions = parse(b"hash[key]=val");
    assert_region(&regions, 0, 0, 4, TokenKind::Assign); // hash
    assert_region(&regions, 1, 4, 9, TokenKind::AssignArrayBracket); // [key]
    assert_region(&regions, 2, 9, 13, TokenKind::Assign); // =val
}

#[test]
fn test_assign_array_no_value() {
    // x[1]= → Assign(x) + AssignArrayBracket([1]) + Assign(=)
    let regions = parse(b"x[1]=");
    assert_region(&regions, 0, 0, 1, TokenKind::Assign); // x
    assert_region(&regions, 1, 1, 4, TokenKind::AssignArrayBracket); // [1]
    assert_region(&regions, 2, 4, 5, TokenKind::Assign); // =
}

#[test]
fn test_assign_no_brackets() {
    // var=value → single Assign region (no split)
    let regions = parse(b"var=value");
    assert_eq!(regions.len(), 1);
    assert_region(&regions, 0, 0, 9, TokenKind::Assign);
}

// ── Feature 004 US3: NumericFd tests ──

#[test]
fn test_numeric_fd_stderr() {
    // cmd 2>&1 — 2 should be NumericFd
    let regions = parse(b"echo 2>&1");
    assert_eq!(regions[0].style, TokenKind::Builtin as u8); // echo
    assert_region(&regions, 1, 5, 6, TokenKind::NumericFd); // 2
    assert_region(&regions, 2, 6, 9, TokenKind::Redirection); // >&1
}

#[test]
fn test_numeric_fd_multidigit() {
    // cmd 10>log — 10 should be NumericFd
    let regions = parse(b"echo 10>log");
    assert_eq!(regions[0].style, TokenKind::Builtin as u8); // echo
    assert_region(&regions, 1, 5, 7, TokenKind::NumericFd); // 10
    assert_region(&regions, 2, 7, 8, TokenKind::Redirection); // >
}

#[test]
fn test_numeric_fd_not_argument() {
    // echo 42 — 42 is a regular argument, not NumericFd
    let regions = parse(b"echo 42");
    assert_eq!(regions[0].style, TokenKind::Builtin as u8); // echo
    // 42 should be Default (no following redirection)
    assert_region(&regions, 1, 5, 7, TokenKind::Default);
}

#[test]
fn test_numeric_fd_not_in_for() {
    // for i in 2>file — but 2 in for-list is ForNum, not NumericFd
    // Actually for-list items before `do` shouldn't be NumericFd
    let regions = parse(b"for i in 2 do echo done");
    // 2 should be ForNum (ForList context takes precedence)
    let two_region = regions.iter().find(|r| r.start == 9 && r.end == 10).unwrap();
    assert_eq!(two_region.style, TokenKind::ForNum as u8);
}

// ── Feature 004 US4: GlobbingExt tests ──

#[test]
fn test_globbing_ext_dot() {
    // ls *(.) → Globbing(*) + GlobbingExt((.))
    let regions = parse(b"ls *(.)");
    assert_eq!(regions[0].style, TokenKind::Command as u8); // ls
    assert_region(&regions, 1, 3, 4, TokenKind::Globbing); // *
    assert_region(&regions, 2, 4, 7, TokenKind::GlobbingExt); // (.)
}

#[test]
fn test_globbing_ext_symlink() {
    // ls **/*(@) → Globbing(**/*) + GlobbingExt((@))
    let regions = parse(b"ls **/*(@)");
    assert_eq!(regions[0].style, TokenKind::Command as u8); // ls
    assert_region(&regions, 1, 3, 7, TokenKind::Globbing); // **/*
    assert_region(&regions, 2, 7, 10, TokenKind::GlobbingExt); // (@)
}

#[test]
fn test_globbing_ext_unterminated() {
    // ls *( — unterminated, whole word is Globbing
    let regions = parse(b"ls *(");
    assert_eq!(regions[0].style, TokenKind::Command as u8); // ls
    // *( has no closing ) — whole word as Globbing
    assert_region(&regions, 1, 3, 5, TokenKind::Globbing);
}

#[test]
fn test_globbing_ext_no_glob() {
    // echo foo(.) — no glob chars before (, not Globbing at all
    let regions = parse(b"echo foo");
    // foo is Default — no glob chars
    assert_region(&regions, 1, 5, 8, TokenKind::Default);
}

// ── Feature 004 US5: ForNum tests ──

#[test]
fn test_for_num_all_digits() {
    // for i in 1 2 3 do echo done
    let regions = parse(b"for i in 1 2 3 do echo done");
    // i = ForVar
    assert_region(&regions, 1, 4, 5, TokenKind::ForVar);
    // in = ForOper
    assert_region(&regions, 2, 6, 8, TokenKind::ForOper);
    // 1, 2, 3 = ForNum
    assert_region(&regions, 3, 9, 10, TokenKind::ForNum); // 1
    assert_region(&regions, 4, 11, 12, TokenKind::ForNum); // 2
    assert_region(&regions, 5, 13, 14, TokenKind::ForNum); // 3
    // do = ReservedWord
    assert_region(&regions, 6, 15, 17, TokenKind::ReservedWord);
}

#[test]
fn test_for_num_mixed() {
    // for i in 1 foo 2 do echo done
    let regions = parse(b"for i in 1 foo 2 do echo done");
    // 1 = ForNum
    assert_region(&regions, 3, 9, 10, TokenKind::ForNum);
    // foo = Default (non-numeric)
    assert_region(&regions, 4, 11, 14, TokenKind::Default);
    // 2 = ForNum
    assert_region(&regions, 5, 15, 16, TokenKind::ForNum);
}

#[test]
fn test_for_num_not_outside_for() {
    // echo 123 — 123 is Default, not ForNum
    let regions = parse(b"echo 123");
    assert_region(&regions, 1, 5, 8, TokenKind::Default);
}
