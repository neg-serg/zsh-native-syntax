#!/usr/bin/env zsh
#
# Regression test: region_highlight positions are character positions.
#
# The engine tokenizes BUFFER as a metafied byte string, while zsh's
# region_highlight counts characters in the wide-char editing line.  The
# C shim must translate the offsets; otherwise every non-ASCII character
# shifts the following regions and the last one can end past the line.
#
# ZSH_NATIVE_SYNTAX_MODULE_DIR points at the directory holding the built
# module (default: <repo>/build, where the Makefile puts it).

emulate -L zsh

module_dir=${ZSH_NATIVE_SYNTAX_MODULE_DIR:-${0:A:h:h:h}/build}
module_path+=($module_dir)

if ! zmodload zsh_native_syntax 2>/dev/null; then
    print -u2 "test_multibyte_offsets: cannot load zsh_native_syntax from $module_dir"
    exit 1
fi

if (( ${#${:-—}} != 1 )); then
    print -u2 "test_multibyte_offsets: skipping, locale is not multibyte"
    exit 0
fi

local fail=0

check_line() {
    local line=$1
    local -a regions
    local entry start end
    local chars=${#line}

    BUFFER=$line
    if ! _znsyn_highlight; then
        print -u2 "test_multibyte_offsets: highlight failed for <$line>"
        fail=1
        return
    fi

    for entry in "${_znsyn_regions[@]}"; do
        if [[ $entry =~ '^([0-9]+) ([0-9]+) ' ]]; then
            start=$match[1]
            end=$match[2]
        else
            print -u2 "test_multibyte_offsets: malformed region <$entry>"
            fail=1
            continue
        fi
        if (( start >= end )); then
            print -u2 "test_multibyte_offsets: empty region <$entry> for <$line>"
            fail=1
        elif (( end > chars )); then
            print -u2 "test_multibyte_offsets: <$entry> ends past $chars characters for <$line>"
            fail=1
        fi
    done
}

check_line 'mv Legal\ Porno\ —\ * ~/vid/1st_level/.nd/'
check_line 'echo Привет мир'
check_line 'echo 日本語 テスト'
check_line 'echo 😀 👍'
check_line 'echo a—b'
check_line 'echo café naïve'
check_line $'echo e\u0301'

exit $fail
