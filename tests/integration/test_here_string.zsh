#!/usr/bin/env zsh
# Integration test: here-string and here-document highlighting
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

echo "=== Here-String with Variables ==="

# TODO: test 'cat <<< $HOME'
# TODO: assert "cat" is command
# TODO: assert "<<<" operator gets redirect style
# TODO: assert "$HOME" gets variable/expansion style

echo ""
echo "=== Here-String Single-Quoted ==="

# TODO: test "cat <<< 'literal text'"
# TODO: assert "<<<" operator gets redirect style
# TODO: assert single-quoted string gets quote style (no expansion)

echo ""
echo "=== Here-Document Delimiter ==="

# TODO: test 'cat <<EOF'
# TODO: assert "cat" is command
# TODO: assert "<<" operator gets redirect style
# TODO: assert "EOF" delimiter gets here-doc delimiter style

zmodload -u zsh_native_syntax

echo ""
echo "Results: $pass passed, $fail failed"
[[ $fail -eq 0 ]]
