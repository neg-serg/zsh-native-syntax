# zsh-native-syntax — ZLE integration
#
# Source this file from .zshrc to enable native syntax highlighting.
# The module must be installed in a directory listed in $module_path.
#
# Usage:
#   source /path/to/zsh-native-syntax.plugin.zsh
#
# Configuration (optional, set BEFORE sourcing):
#   typeset -gA ZSH_NATIVE_SYNTAX_STYLES
#   ZSH_NATIVE_SYNTAX_STYLES[command]="fg=green,bold"
#   ZSH_NATIVE_SYNTAX_STYLES[unknown-token]="fg=red,bold"

# Guard against double-sourcing
[[ -n "${_ZNSYN_LOADED:-}" ]] && return 0

# Load the compiled module
zmodload zsh_native_syntax 2>/dev/null || {
    print -u2 "zsh-native-syntax: failed to load module (check module_path)"
    return 1
}

# The widget function called on every line redraw
_znsyn_widget() {
    # _znsyn_highlight reads BUFFER (set by ZLE) and writes _znsyn_regions
    _znsyn_highlight || return

    # Copy results to the special region_highlight parameter
    # Filter out our old entries first, then append new ones
    local -a new_rh
    local entry
    for entry in "${region_highlight[@]}"; do
        case "$entry" in
            *"memo=zsh-native-syntax"*) ;;
            *) new_rh+=("$entry") ;;
        esac
    done

    # Append our highlighting regions
    new_rh+=("${_znsyn_regions[@]}")
    region_highlight=("${new_rh[@]}")
}

# Register as a zle widget bound to pre-redraw
zle -N zle-line-pre-redraw _znsyn_widget

_ZNSYN_LOADED=1
