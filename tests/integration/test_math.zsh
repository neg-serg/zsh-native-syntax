#!/usr/bin/env zsh
# Integration test: math expression highlighting ($(( )), (( )), errors)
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

echo "=== Dollar-Paren-Paren Math ==="

# TODO: test 'echo $((1+2))'
# TODO: assert "echo" is builtin
# TODO: assert "$((" opener gets correct style
# TODO: assert arithmetic expression inside gets math style
# TODO: assert "))" closer gets correct style

echo ""
echo "=== Standalone Paren-Paren ==="

# TODO: test '(( x = 1 + 2 ))'
# TODO: assert "((" opener is styled as reserved/math delimiter
# TODO: assert "))" closer is styled as reserved/math delimiter
# TODO: assert content between delimiters gets math expression style

echo ""
echo "=== Math with Errors ==="

# TODO: test incomplete math, e.g. 'echo $(( 1 +'
# TODO: test unmatched (( without )), e.g. '(( x = 1'
# TODO: assert error/incomplete regions are styled appropriately

zmodload -u zsh_native_syntax

echo ""
echo "Results: $pass passed, $fail failed"
[[ $fail -eq 0 ]]
