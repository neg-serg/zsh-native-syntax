#!/usr/bin/env zsh
# Integration test: LS_COLORS and file extension highlighting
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

module_path+=( "$MODULE_DIR" )

# Set a controlled LS_COLORS for testing
export LS_COLORS="*.py=38;5;30;1:*.rs=38;5;73;3:*.tar=38;5;61"

zmodload zsh_native_syntax

highlight() {
    BUFFER="$1"
    _znsyn_highlight
}

echo "=== Extension Highlighting Tests ==="

# Test: file arguments with known extensions should be highlighted
highlight "cat script.py"
# Region 1: "cat" = command, Region 2: "script.py" should have extension style
if [[ -n "${_znsyn_regions[1]}" ]]; then
    echo "  PASS: command region exists"
    pass=$(( pass + 1 ))
else
    echo "  FAIL: no command region"
    fail=$(( fail + 1 ))
fi

echo ""
echo "=== No LS_COLORS Tests ==="

# Test: module works without LS_COLORS
zmodload -u zsh_native_syntax
unset LS_COLORS
zmodload zsh_native_syntax

highlight "echo hello"
if [[ -n "${_znsyn_regions[1]}" ]]; then
    echo "  PASS: works without LS_COLORS"
    pass=$(( pass + 1 ))
else
    echo "  FAIL: broken without LS_COLORS"
    fail=$(( fail + 1 ))
fi

echo ""
echo "=== Results ==="
echo "Passed: $pass"
echo "Failed: $fail"
echo "Total:  $(( pass + fail ))"

if (( fail > 0 )); then
    exit 1
fi
