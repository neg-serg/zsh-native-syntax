#!/usr/bin/env zsh
# Comprehensive integration test suite — covers all token types, edge cases, stress tests
set -e

MODULE_DIR="${0:A:h}/../../build"

pass=0
fail=0
total=0

assert_highlight() {
    local desc="$1" buffer="$2" expected_count="$3"
    shift 3
    total=$(( total + 1 ))

    BUFFER="$buffer"
    _znsyn_highlight

    if [[ "${#_znsyn_regions[@]}" != "$expected_count" ]]; then
        echo "  FAIL: $desc — expected $expected_count regions, got ${#_znsyn_regions[@]}"
        for r in "${_znsyn_regions[@]}"; do echo "    $r"; done
        fail=$(( fail + 1 ))
        return
    fi

    # Check each expected pattern (passed as remaining args)
    local idx=1
    local arg
    for arg in "$@"; do
        local region="${_znsyn_regions[$idx]}"
        case "$region" in
            *"$arg"*)
                ;;
            *)
                echo "  FAIL: $desc — region $idx expected to contain '$arg'"
                echo "    actual: $region"
                fail=$(( fail + 1 ))
                return
                ;;
        esac
        idx=$(( idx + 1 ))
    done

    echo "  PASS: $desc"
    pass=$(( pass + 1 ))
}

assert_no_crash() {
    local desc="$1" buffer="$2"
    total=$(( total + 1 ))
    BUFFER="$buffer"
    _znsyn_highlight
    echo "  PASS: $desc"
    pass=$(( pass + 1 ))
}

module_path+=( "$MODULE_DIR" )
zmodload zsh_native_syntax

echo "=== 1. Basic Commands ==="
assert_highlight "simple builtin"     "echo hello"          2  "fg=green" "none"
assert_highlight "simple external"    "ls"                  1  "fg=green"
assert_highlight "unknown command"    "xyzzy_notexist"      1  "fg=red,bold"
assert_highlight "precommand"         "sudo ls"             2  "fg=green,underline" "fg=green"
assert_highlight "command with args"  "echo a b c"          4  "fg=green" "none" "none" "none"

echo ""
echo "=== 2. Quoting ==="
assert_highlight "single quote"       "echo 'hello'"        2  "fg=green" "fg=yellow"
assert_highlight "double quote"       'echo "hello"'        2  "fg=green" "fg=yellow"
assert_highlight "empty single q"     "echo ''"             2  "fg=green" "fg=yellow"
assert_highlight "empty double q"     'echo ""'             2  "fg=green" "fg=yellow"

echo ""
echo "=== 3. Operators ==="
assert_highlight "pipe"               "ls | wc"             3  "fg=green" "none" "fg=green"
assert_highlight "double pipe"        "false || echo ok"    4  "fg=green" "none" "fg=green" "none"
assert_highlight "double amp"         "true && echo ok"     4  "fg=green" "none" "fg=green" "none"
assert_highlight "semicolon"          "echo a; echo b"      5  "fg=green" "none" "none" "fg=green" "none"
assert_highlight "redirect"           "echo x > /dev/null"  7  "fg=green" "none" "fg=yellow" "fg=blue" "underline" "fg=blue" "underline"

echo ""
echo "=== 4. Expansions ==="
assert_no_crash  "dollar var"          'echo $HOME'
assert_no_crash  "dollar brace"        'echo ${HOME}'
assert_no_crash  "command sub"         'echo $(date)'
assert_no_crash  "arithmetic"          'echo $((1+2))'
assert_no_crash  "backtick"            'echo `date`'

echo ""
echo "=== 5. Reserved Words ==="
assert_no_crash  "if statement"        "if true; then echo yes; fi"
assert_no_crash  "for loop"            "for i in 1 2 3; do echo x; done"
assert_no_crash  "while loop"          "while true; do break; done"
assert_no_crash  "case statement"      'case x in a) echo a;; esac'

echo ""
echo "=== 6. Paths and Globs ==="
assert_no_crash  "existing path"       "ls /tmp"
assert_no_crash  "nonexisting path"    "ls /nonexistent_xyz_123"
assert_no_crash  "glob star"           "ls *.txt"
assert_no_crash  "glob question"       "ls file?.txt"
assert_no_crash  "double star"         "ls **/*.rs"

echo ""
echo "=== 7. Comments ==="
assert_no_crash  "comment at start"    "# this is a comment"
assert_no_crash  "comment after cmd"   "echo hello # comment"

echo ""
echo "=== 8. Assignments ==="
assert_no_crash  "simple assign"       "FOO=bar"
assert_no_crash  "assign with cmd"     "FOO=bar echo test"
assert_no_crash  "path assign"         "PATH=/usr/bin:/bin"

echo ""
echo "=== 9. Options ==="
assert_no_crash  "short option"        "ls -la"
assert_no_crash  "long option"         "grep --color=auto"
assert_no_crash  "mixed options"       "ls -la --sort=size"

echo ""
echo "=== 10. Edge Cases ==="
assert_no_crash  "empty input"         ""
assert_no_crash  "whitespace only"     "   "
assert_no_crash  "tab separated"       "echo\thello"
assert_no_crash  "many spaces"         "echo    hello    world"
assert_no_crash  "single char cmd"     "a"
assert_no_crash  "special chars"       'echo !@#$%^&*'
assert_no_crash  "long input"          "$(printf 'echo %s ' $(seq 1 200))"
assert_no_crash  "nested quotes"       "echo 'hello \"world\"'"
assert_no_crash  "escaped chars"       'echo hello\ world'
assert_no_crash  "continuation"        "echo hello \\"

echo ""
echo "=== 11. Complex Commands ==="
assert_no_crash  "pipeline"            "cat /etc/passwd | grep root | head -1"
assert_no_crash  "subshell pipeline"   "echo \$(ls | wc -l)"
assert_no_crash  "redirect chain"      "cmd 2>&1 > /dev/null"
assert_no_crash  "multi redirect"      "cmd < input > output 2> errors"
assert_no_crash  "here string"         "cat <<< 'hello'"

echo ""
echo "=== 12. Stress Test ==="
# 100 consecutive highlight calls
for i in $(seq 1 100); do
    BUFFER="echo stress_test_$i"
    _znsyn_highlight
done
echo "  PASS: 100 consecutive calls"
pass=$(( pass + 1 ))
total=$(( total + 1 ))

# Rapid varying-length inputs
for len in 1 5 10 50 100 500 1000; do
    BUFFER="$(printf 'x%.0s' $(seq 1 $len))"
    _znsyn_highlight
done
echo "  PASS: varying length inputs (1-1000 chars)"
pass=$(( pass + 1 ))
total=$(( total + 1 ))

# Load/unload cycle
zmodload -u zsh_native_syntax
for cycle in $(seq 1 10); do
    zmodload zsh_native_syntax
    BUFFER="echo cycle_$cycle"
    _znsyn_highlight
    zmodload -u zsh_native_syntax
done
zmodload zsh_native_syntax  # reload for final check
echo "  PASS: 10 load/unload cycles"
pass=$(( pass + 1 ))
total=$(( total + 1 ))

zmodload -u zsh_native_syntax

echo ""
echo "Results: $pass passed, $fail failed (out of $total tests)"
[[ $fail -eq 0 ]]
