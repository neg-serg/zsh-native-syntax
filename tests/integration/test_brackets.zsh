#!/usr/bin/env zsh
# Integration test: bracket level highlighting (nesting, pairing, unmatched)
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

assert_min_regions() {
    local desc="$1" minimum="$2"
    if (( ${#_znsyn_regions[@]} >= minimum )); then
        echo "  PASS: $desc"
        pass=$(( pass + 1 ))
    else
        echo "  FAIL: $desc (expected >= $minimum regions, got ${#_znsyn_regions[@]})"
        for r in "${_znsyn_regions[@]}"; do echo "    $r"; done
        fail=$(( fail + 1 ))
    fi
}

assert_region_has_memo() {
    local desc="$1" idx="$2"
    local region="${_znsyn_regions[$idx]}"
    if [[ "$region" == *"memo=zsh-native-syntax"* ]]; then
        echo "  PASS: $desc"
        pass=$(( pass + 1 ))
    else
        echo "  FAIL: $desc (region $idx missing memo tag)"
        echo "    actual: $region"
        fail=$(( fail + 1 ))
    fi
}

module_path+=( "$MODULE_DIR" )
zmodload zsh_native_syntax

highlight() {
    BUFFER="$1"
    _znsyn_highlight
}

echo "=== Bracket Nesting Levels ==="

# Single-level parentheses: (echo hello)
# Expect at least 3 regions: ( + command/arg + )
highlight "(echo hello)"
assert_min_regions "single-level parens produce regions" 3
# The opening paren region (index 1 in zsh 1-based arrays) should carry the memo tag
assert_region_has_memo "opening paren has memo tag" 1
# The closing paren region (last) should carry the memo tag
assert_region_has_memo "closing paren has memo tag" ${#_znsyn_regions[@]}

# Two-level nesting: ((a))
# Expect at least 4 bracket-related regions (outer open, inner open, inner close, outer close)
highlight "((a))"
assert_min_regions "two-level parens produce enough regions" 4
assert_region_has_memo "outer open paren has memo tag" 1
assert_region_has_memo "inner open paren has memo tag" 2

# Verify distinct styles at different nesting depths
# Region 1 (outer open) and region 2 (inner open) should differ in style
# if bracket-level assignment is implemented
highlight "((a))"
local outer_style="${_znsyn_regions[1]}"
local inner_style="${_znsyn_regions[2]}"
if [[ "$outer_style" != "$inner_style" ]]; then
    echo "  PASS: nesting level 1 has distinct style from level 2"
    pass=$(( pass + 1 ))
else
    echo "  FAIL: nesting level 1 should have distinct style from level 2"
    echo "    outer: $outer_style"
    echo "    inner: $inner_style"
    fail=$(( fail + 1 ))
fi

echo ""
echo "=== Paired Bracket Matching ==="

# Matching parens in subshell: (ls)
# Expect at least 3 regions: ( + command + )
highlight "(ls)"
assert_min_regions "subshell parens produce regions" 3
assert_region_has_memo "subshell open paren has memo" 1
assert_region_has_memo "subshell close paren has memo" ${#_znsyn_regions[@]}

# Matching parens in command substitution: $(date)
# Expect regions including $( delimiter and )
highlight 'echo $(date)'
assert_min_regions "cmd sub produces regions" 2
assert_region_has_memo "cmd sub first region has memo" 1

echo ""
echo "=== Unmatched Brackets ==="

# Lone opening paren: (echo
# Expect the opening paren region to exist but signal an error
highlight "(echo"
assert_min_regions "unmatched open paren produces regions" 1
assert_region_has_memo "unmatched open paren has memo" 1

# Lone closing paren: )echo
# Expect the closing paren region to exist but signal an error
highlight ")echo"
assert_min_regions "unmatched close paren produces regions" 1
assert_region_has_memo "unmatched close paren has memo" 1

# Lone opening paren after command: echo (
highlight "echo ("
assert_min_regions "trailing open paren produces regions" 2
assert_region_has_memo "trailing open paren has memo" 1

# Lone closing paren after command: echo )
highlight "echo )"
assert_min_regions "trailing close paren produces regions" 2
assert_region_has_memo "trailing close paren has memo" 1

echo ""
echo "=== Deep Nesting Cycling ==="

# Four levels of nesting should cycle: levels 1, 2, 3, 1
highlight "((((a))))"
assert_min_regions "four-level nesting produces enough regions" 8
assert_region_has_memo "deepest nesting region has memo" 4

# Five levels of nesting: levels 1, 2, 3, 1, 2
highlight "(((((a)))))"
assert_min_regions "five-level nesting produces enough regions" 10
assert_region_has_memo "five-level outermost open has memo" 1
assert_region_has_memo "five-level innermost open has memo" 5

# Verify cycling: region 1 (level 1) and region 4 (level 1 again) should share style
highlight "((((a))))"
local level1_style="${_znsyn_regions[1]}"
local level4_style="${_znsyn_regions[4]}"
if [[ "$level1_style" == "$level4_style" ]]; then
    echo "  PASS: depth 4 cycles back to same style as depth 1"
    pass=$(( pass + 1 ))
else
    echo "  FAIL: depth 4 should cycle back to depth 1 style"
    echo "    depth 1: $level1_style"
    echo "    depth 4: $level4_style"
    fail=$(( fail + 1 ))
fi

zmodload -u zsh_native_syntax

echo ""
echo "Results: $pass passed, $fail failed"
[[ $fail -eq 0 ]]
