#!/usr/bin/env zsh
# Integration test: module lifecycle (load/unload) and basic highlighting
set -e

MODULE_DIR="${0:A:h}/../../build"

pass=0
fail=0

assert_eq() {
    local desc="$1" expected="$2" actual="$3"
    if [[ "$expected" == "$actual" ]]; then
        echo "  PASS: $desc"
        pass=$(( pass + 1 ))
    else
        echo "  FAIL: $desc"
        echo "    expected: $expected"
        echo "    actual:   $actual"
        fail=$(( fail + 1 ))
    fi
}

assert_contains() {
    local desc="$1" needle="$2" haystack="$3"
    case "$haystack" in
        *"$needle"*)
            echo "  PASS: $desc"
            pass=$(( pass + 1 ))
            ;;
        *)
            echo "  FAIL: $desc"
            echo "    expected to contain: $needle"
            echo "    actual: $haystack"
            fail=$(( fail + 1 ))
            ;;
    esac
}

assert_not_empty() {
    local desc="$1" val="$2"
    if [[ -n "$val" ]]; then
        echo "  PASS: $desc"
        pass=$(( pass + 1 ))
    else
        echo "  FAIL: $desc (empty)"
        fail=$(( fail + 1 ))
    fi
}

echo "=== Module Lifecycle Tests ==="

# Test 1: Module loads
module_path+=( "$MODULE_DIR" )
zmodload zsh_native_syntax
assert_eq "module loads" "0" "$?"

# Test 2: Builtin exists
whence -w _znsyn_highlight | grep -q builtin
assert_eq "builtin registered" "0" "$?"

# Test 3: Basic highlight
BUFFER="echo hello"
_znsyn_highlight
assert_not_empty "produces regions" "${_znsyn_regions[*]}"

# Test 4: Correct number of regions (echo=1, hello=1)
assert_eq "two regions for 'echo hello'" "2" "${#_znsyn_regions[@]}"

# Test 5: First region is green (command)
assert_contains "echo is green" "fg=green" "${_znsyn_regions[1]}"

# Test 6: Memo tag present
assert_contains "memo tag present" "memo=zsh-native-syntax" "${_znsyn_regions[1]}"

# Test 7: Consecutive calls don't crash
for i in $(seq 1 50); do
    BUFFER="echo test_${i}"
    _znsyn_highlight
done
assert_eq "50 consecutive calls succeed" "0" "$?"

# Test 8: Empty buffer handled
BUFFER=""
_znsyn_highlight
assert_eq "empty buffer returns 0" "0" "$?"

# Test 9: Unknown command gets red
BUFFER="xyzzy_nonexistent_cmd"
_znsyn_highlight
assert_contains "unknown cmd is red" "fg=red" "${_znsyn_regions[1]}"

# Test 10: Module unloads cleanly
zmodload -u zsh_native_syntax
assert_eq "module unloads" "0" "$?"

# Test 11: Builtin gone after unload
if whence -w _znsyn_highlight >/dev/null 2>&1; then
    echo "  FAIL: builtin still exists after unload"
    fail=$(( fail + 1 ))
else
    echo "  PASS: builtin removed after unload"
    pass=$(( pass + 1 ))
fi

echo ""
echo "Results: $pass passed, $fail failed"
[[ $fail -eq 0 ]]
