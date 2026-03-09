#!/usr/bin/env zsh
# Integration test: for-loop highlighting (standard, C-style, for-as-argument)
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

echo "=== Standard For-Loop ==="

# TODO: test "for i in 1 2 3; do echo $i; done"
# TODO: assert "for" is reserved word
# TODO: assert "in" is reserved word
# TODO: assert "do" / "done" are reserved words
# TODO: assert loop variable "i" gets correct style

echo ""
echo "=== C-Style For-Loop ==="

# TODO: test "for (( i=0; i<10; i++ )); do echo $i; done"
# TODO: assert "for" is reserved word
# TODO: assert (( and )) delimiters get correct style
# TODO: assert arithmetic content inside (( )) gets correct style

echo ""
echo "=== For as Argument ==="

# TODO: test "echo for" — "for" as plain argument, not reserved word
# TODO: test "cmd --flag for" — "for" after option is argument
# TODO: assert "for" in argument position is NOT styled as reserved word

zmodload -u zsh_native_syntax

echo ""
echo "Results: $pass passed, $fail failed"
[[ $fail -eq 0 ]]
