#!/usr/bin/env zsh
# Integration test: highlighting correctness for various syntax patterns
set -e

MODULE_DIR="${0:A:h}/../../build"

pass=0
fail=0

assert_region() {
    local desc="$1" idx="$2" expected_start="$3" expected_end="$4" expected_style="$5"
    local region="${_znsyn_regions[$idx]}"
    local expected="${expected_start} ${expected_end} ${expected_style} memo=zsh-native-syntax"
    if [[ "$region" == "$expected" ]]; then
        echo "  PASS: $desc"
        pass=$(( pass + 1 ))
    else
        echo "  FAIL: $desc"
        echo "    expected: $expected"
        echo "    actual:   $region"
        fail=$(( fail + 1 ))
    fi
}

assert_region_count() {
    local desc="$1" expected="$2"
    if [[ "${#_znsyn_regions[@]}" == "$expected" ]]; then
        echo "  PASS: $desc"
        pass=$(( pass + 1 ))
    else
        echo "  FAIL: $desc (expected $expected regions, got ${#_znsyn_regions[@]})"
        for r in "${_znsyn_regions[@]}"; do echo "    $r"; done
        fail=$(( fail + 1 ))
    fi
}

module_path+=( "$MODULE_DIR" )
zmodload zsh_native_syntax

highlight() {
    BUFFER="$1"
    _znsyn_highlight
}

echo "=== Command Classification ==="

highlight "echo hello"
assert_region "echo is builtin (green)" 1 0 4 "fg=green"
assert_region "hello is default arg" 2 5 10 "none"

highlight "nonexistent_cmd_xyz"
assert_region "unknown cmd is red,bold" 1 0 19 "fg=red,bold"

highlight "sudo ls"
assert_region "sudo is precommand" 1 0 4 "fg=green,underline"
assert_region "ls after precommand is command" 2 5 7 "fg=green"

echo ""
echo "=== Quoting ==="

highlight "echo 'hello world'"
assert_region "echo before quote" 1 0 4 "fg=green"
assert_region "single-quoted string" 2 5 18 "fg=yellow"

highlight 'echo "hello"'
assert_region "double-quoted string" 2 5 12 "fg=yellow"

echo ""
echo "=== Operators ==="

highlight "ls | grep foo"
assert_region "ls before pipe" 1 0 2 "fg=green"
assert_region "pipe operator" 2 3 4 "none"
assert_region "grep after pipe is command" 3 5 9 "fg=green"

highlight "echo hello > /tmp/test"
assert_region "redirect operator" 3 11 12 "fg=yellow"

echo ""
echo "=== Paths ==="

highlight "ls /tmp"
# /tmp is a directory → sub-regions: "/" (PathSeparator) + "tmp" (PathToDir)
assert_region "/tmp path separator" 2 3 4 "fg=blue"
assert_region "/tmp dir segment" 3 4 7 "underline"

echo ""
echo "=== Globs ==="

highlight "ls *.txt"
assert_region "glob pattern" 2 3 8 "fg=blue,bold"

echo ""
echo "=== Reserved Words ==="

highlight "if true; then echo yes; fi"
assert_region "if is reserved word" 1 0 2 "fg=yellow"

echo ""
echo "=== Comments ==="

highlight "echo hello # comment"
# The parser should produce regions for echo, hello, and # comment
# Find the comment region
local found_comment=0
for r in "${_znsyn_regions[@]}"; do
    case "$r" in
        *"fg=black,bold"*) found_comment=1 ;;
    esac
done
if [[ $found_comment -eq 1 ]]; then
    echo "  PASS: comment highlighted"
    pass=$(( pass + 1 ))
else
    echo "  FAIL: comment not highlighted"
    for r in "${_znsyn_regions[@]}"; do echo "    $r"; done
    fail=$(( fail + 1 ))
fi

zmodload -u zsh_native_syntax

echo ""
echo "Results: $pass passed, $fail failed"
[[ $fail -eq 0 ]]
