#!/usr/bin/env zsh
# Integration test: miscellaneous token highlighting (test brackets, variables, arrays, globs)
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

echo "=== Single Square Bracket ==="

# TODO: test '[ -f /etc/passwd ]'
# TODO: assert "[" gets builtin/test style
# TODO: assert "-f" gets option/flag style
# TODO: assert "]" gets builtin/test style

echo ""
echo "=== Double Square Bracket ==="

# TODO: test '[[ -n $var ]]'
# TODO: assert "[[" gets reserved word style
# TODO: assert "-n" gets option/flag style
# TODO: assert "]]" gets reserved word style

echo ""
echo "=== Standalone Variable ==="

# TODO: test 'echo $PATH'
# TODO: assert "$PATH" gets variable/expansion style
# TODO: test 'echo $?'
# TODO: assert "$?" gets special variable style

echo ""
echo "=== Array Bracket Assignment ==="

# TODO: test 'arr=(a b c)'
# TODO: assert "arr" gets assignment style
# TODO: assert "(" array opener gets correct style
# TODO: assert ")" array closer gets correct style

echo ""
echo "=== Extended Glob Qualifier ==="

# TODO: test 'ls *(.) '  — glob qualifier for regular files
# TODO: test 'ls *(@)'   — glob qualifier for symlinks
# TODO: assert glob qualifier parens and content get correct style

zmodload -u zsh_native_syntax

echo ""
echo "Results: $pass passed, $fail failed"
[[ $fail -eq 0 ]]
