#!/usr/bin/env zsh
# Integration test: case statement highlighting (patterns, alternation, structure)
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

echo "=== Basic Case Statement ==="

# TODO: test 'case $x in a) echo a;; esac'
# TODO: assert "case" is reserved word
# TODO: assert "in" is reserved word
# TODO: assert "esac" is reserved word
# TODO: assert ";;" terminator gets correct style

echo ""
echo "=== Case with Glob Patterns ==="

# TODO: test 'case $f in *.txt) echo text;; *.sh) echo shell;; esac'
# TODO: assert glob pattern "*.txt" gets glob style
# TODO: assert glob pattern "*.sh" gets glob style
# TODO: assert ")" pattern terminator gets correct style

echo ""
echo "=== Case with Pipe Alternation ==="

# TODO: test 'case $x in a|b|c) echo match;; esac'
# TODO: assert "|" inside case pattern gets correct style (not pipeline)
# TODO: assert each alternation branch is styled as pattern, not command

zmodload -u zsh_native_syntax

echo ""
echo "Results: $pass passed, $fail failed"
[[ $fail -eq 0 ]]
