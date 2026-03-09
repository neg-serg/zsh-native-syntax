#!/usr/bin/env zsh
# Integration test: parameter expansion highlighting (defaults, trims, length, nesting)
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

echo "=== Default Value Expansion ==="

# TODO: test 'echo ${var:-default}'
# TODO: assert "${" opener gets expansion style
# TODO: assert ":-" operator gets operator style
# TODO: assert "default" gets correct style
# TODO: assert "}" closer gets expansion style

echo ""
echo "=== Trim Operators ==="

# TODO: test 'echo ${var#pattern}'   — shortest prefix trim
# TODO: test 'echo ${var##pattern}'  — longest prefix trim
# TODO: test 'echo ${var%pattern}'   — shortest suffix trim
# TODO: test 'echo ${var%%pattern}'  — longest suffix trim
# TODO: assert "#", "##", "%", "%%" operators get correct style

echo ""
echo "=== Length Operator ==="

# TODO: test 'echo ${#var}'
# TODO: assert "#" length operator gets correct style
# TODO: assert variable name gets correct style

echo ""
echo "=== Nested Expansion ==="

# TODO: test 'echo ${${var}}'
# TODO: test 'echo ${var:-${other}}'
# TODO: assert inner expansion gets correct nested style
# TODO: assert outer expansion delimiters get correct style

zmodload -u zsh_native_syntax

echo ""
echo "Results: $pass passed, $fail failed"
[[ $fail -eq 0 ]]
