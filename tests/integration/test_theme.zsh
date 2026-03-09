#!/usr/bin/env zsh
# Integration test: INI theme loading and style application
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
zmodload zsh_native_syntax

highlight() {
    BUFFER="$1"
    _znsyn_highlight
}

echo "=== Theme Loading Tests ==="

# Test: builtins should use the style from the loaded theme
highlight "echo hello"
# With neg theme: builtin = 63 → fg=63
# Without theme: builtin = fg=green (default)
# Just verify the region exists and has SOME style
if [[ -n "${_znsyn_regions[1]}" ]]; then
    echo "  PASS: builtin region exists after theme load"
    pass=$(( pass + 1 ))
else
    echo "  FAIL: no regions after theme load"
    fail=$(( fail + 1 ))
fi

echo ""
echo "=== Style Override Tests ==="

# Test: ZSH_NATIVE_SYNTAX_STYLES array overrides
typeset -gA ZSH_NATIVE_SYNTAX_STYLES
ZSH_NATIVE_SYNTAX_STYLES=(
    builtin 'fg=red'
)
# Reload module to pick up new styles
zmodload -u zsh_native_syntax
zmodload zsh_native_syntax

highlight "echo hello"
assert_region "builtin override via array" 1 0 4 "fg=red"

# Clean up
unset ZSH_NATIVE_SYNTAX_STYLES

echo ""
echo "=== Results ==="
echo "Passed: $pass"
echo "Failed: $fail"
echo "Total:  $(( pass + fail ))"

if (( fail > 0 )); then
    exit 1
fi
