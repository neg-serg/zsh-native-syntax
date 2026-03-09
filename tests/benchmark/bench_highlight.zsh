#!/usr/bin/env zsh
# Benchmark: zsh-native-syntax highlighting performance
# Usage: zsh tests/benchmark/bench_highlight.zsh

MODULE_DIR="${0:A:h}/../../build"
ITERATIONS=1000

zmodload zsh/datetime

# Generate test inputs
typeset -a inputs
inputs=(
    "echo hello"
    "ls -la /tmp | grep test > /dev/null 2>&1"
    "for i in 1 2 3; do echo \$i; done"
    "cat /etc/passwd | grep root | head -1 && echo 'found' || echo 'not found'"
    "FOO=bar echo \"\${HOME}/path\" 'single' \$(date) \$((1+2)) # comment"
)

module_path+=( "$MODULE_DIR" )
zmodload zsh_native_syntax

echo "=== zsh-native-syntax benchmark ($ITERATIONS iterations each) ==="
echo ""

for input in "${inputs[@]}"; do
    local start_t=$EPOCHREALTIME

    repeat $ITERATIONS; do
        BUFFER="$input"
        _znsyn_highlight
    done

    local end_t=$EPOCHREALTIME
    local elapsed_us=$(( (end_t - start_t) * 1000000.0 ))
    local per_call_us=$(( elapsed_us / ITERATIONS ))

    local display="${input}"
    if [[ ${#display} -gt 60 ]]; then
        display="${display:0:57}..."
    fi
    printf "  %-62s %8.2f μs/call\n" "$display" "$per_call_us"
done

zmodload -u zsh_native_syntax

echo ""
echo "Done. ($ITERATIONS iterations per input)"
