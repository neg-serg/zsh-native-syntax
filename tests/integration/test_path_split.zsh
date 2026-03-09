#!/usr/bin/env zsh
# Integration test: path separator highlighting and directory styling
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

echo "=== Path Separator Tests ==="

# Test: /tmp should have path separators highlighted
highlight "cat /tmp"
# Region 1: "cat" = command
# Remaining regions should split /tmp into path separator + path segments
if [[ "${#_znsyn_regions[@]}" -ge 2 ]]; then
    echo "  PASS: path argument produces regions"
    pass=$(( pass + 1 ))
else
    echo "  FAIL: expected at least 2 regions for 'cat /tmp'"
    for r in "${_znsyn_regions[@]}"; do echo "    $r"; done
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
