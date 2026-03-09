# zsh-native-syntax

A native zsh module for real-time syntax highlighting, written in Rust with a thin C shim for ZLE integration. Replaces interpreted zsh-based highlighters with a compiled solution that runs **100-1000x faster**.

## Features

- **72 distinct token types** — commands, builtins, aliases, functions, paths, globs, strings, redirections, parameter expansions, math expressions, bracket matching, and more
- **Sub-100&mu;s latency** — highlighting completes in microseconds, not milliseconds. No perceptible delay on any input length
- **Rich path highlighting** — directories, path separators, and `~` tilde prefixes each get distinct colors
- **INI theme files** — customize every token color via simple INI configuration, compatible with [fast-syntax-highlighting](https://github.com/zdharma-continuum/fast-syntax-highlighting) themes
- **LS_COLORS integration** — file extension colors from your `$LS_COLORS` are used automatically
- **Bracket matching** — rainbow bracket levels (3 depth levels) with cursor-aware paired bracket highlighting
- **Zero-configuration** — sensible defaults that work on both dark and light terminals
- **Drop-in style keys** — uses the same style key names as zsh-syntax-highlighting for easy migration

### Supported Syntax

| Category | Elements |
|----------|----------|
| Commands | builtins, externals, functions, aliases, reserved words, precommands, hashed commands |
| Quoting | `'single'`, `"double"`, `` `backtick` ``, `$'dollar'` |
| Expansions | `$(command)`, `${parameter}`, `$((math))`, `$variable` |
| Paths | directories, files, path separators, `~`/`~user` tilde, globbing, extended glob qualifiers |
| Redirections | `>`, `>>`, `<`, `>&`, numeric file descriptors (`2>&1`) |
| Control flow | `for`/`while`/`if`/`case`/`select` with contextual highlighting of loop variables, numeric items, case patterns |
| Assignments | `var=value`, `arr[idx]=value` with distinct bracket highlighting |
| Other | comments, history expansion (`!!`, `!$`), here-strings, options (`-f`, `--flag`) |

## Requirements

- **zsh** >= 5.9
- **Rust** toolchain (stable)
- **C compiler** (gcc or clang)
- **zsh development headers** (for building the C module)

## Installation

### Build from source

```bash
# Clone
git clone https://github.com/neg-serg/zsh-native-syntax.git
cd zsh-native-syntax

# Fetch zsh headers (if you don't have zsh source)
make fetch-zsh-headers

# Build
make

# Install to zsh module path
make install
```

If you have zsh source elsewhere, point to it:

```bash
make ZSH_SRC=/path/to/zsh/Src
```

### Enable

Add to your `.zshrc`:

```zsh
source /path/to/zsh-native-syntax.plugin.zsh
```

Or if the module is in your `$module_path`:

```zsh
zmodload zsh_native_syntax
source /path/to/zsh-native-syntax.plugin.zsh
```

## Configuration

### Style Customization

Override any token style via the `ZSH_NATIVE_SYNTAX_STYLES` associative array. Set these **before** sourcing the plugin:

```zsh
typeset -gA ZSH_NATIVE_SYNTAX_STYLES
ZSH_NATIVE_SYNTAX_STYLES[command]="fg=green,bold"
ZSH_NATIVE_SYNTAX_STYLES[unknown-token]="fg=red,bold"
ZSH_NATIVE_SYNTAX_STYLES[path]="fg=cyan"
ZSH_NATIVE_SYNTAX_STYLES[globbing]="fg=magenta,bold"
ZSH_NATIVE_SYNTAX_STYLES[single-quoted-argument]="fg=yellow"
ZSH_NATIVE_SYNTAX_STYLES[double-quoted-argument]="fg=yellow"
ZSH_NATIVE_SYNTAX_STYLES[comment]="fg=244"
```

Style values support: `fg=COLOR`, `bg=COLOR`, `bold`, `italic`, `underline`, `standout`, `strikethrough`. Colors can be named (`red`, `blue`), 256-palette (`fg=30`), or true-color (`fg=#ff8800`).

### INI Theme Files

Load a theme from an INI file:

```zsh
ZSH_NATIVE_SYNTAX_THEME="$HOME/.config/zsh/syntax-theme.ini"
```

Example INI theme:

```ini
[base]
default = none
unknown-token = fg=red,bold
commandseparator = fg=cyan
redirection = fg=yellow
comment = fg=244,italic

[command-point]
builtin = fg=green,bold
command = fg=green
function = fg=blue,bold
alias = fg=cyan
reserved-word = fg=yellow,bold

[arguments]
single-quoted-argument = fg=yellow
double-quoted-argument = fg=yellow
single-hyphen-option = fg=cyan
double-hyphen-option = fg=cyan

[paths]
path = fg=white
pathseparator = fg=blue,bold
path-to-dir = fg=white,bold
path-tilde = fg=green

[brackets]
bracket-level-1 = fg=cyan,bold
bracket-level-2 = fg=green,bold
bracket-level-3 = fg=magenta,bold

[file-extensions]
py = 30,bold
rs = 73,italic
tar = 61
```

## Architecture

```
zsh-native-syntax/
├── rust-engine/         # Rust syntax parsing engine
│   └── src/
│       ├── parser.rs    # Recursive descent parser for zsh syntax
│       ├── tokens.rs    # 72 token type definitions
│       ├── engine.rs    # Highlighting engine with region output
│       ├── scanner.rs   # Byte-level input scanner
│       ├── style.rs     # Style specification parser
│       ├── theme.rs     # INI theme & LS_COLORS loader
│       ├── classifier.rs # Command type classification (FFI)
│       └── lib.rs       # C ABI exports
├── c-shim/              # Minimal C module for zsh integration
│   ├── module.c         # ZLE hooks, region_highlight bridge
│   └── command_classify.c # Command lookup via zsh hash tables
├── Makefile             # Build orchestration
└── zsh-native-syntax.plugin.zsh  # ZLE widget registration
```

The C shim (~500 lines) handles zsh module boilerplate and ZLE integration. The Rust engine (~4000 lines) does all parsing and highlighting logic, communicating via C ABI. This separation keeps zsh internals isolated in C while the parser benefits from Rust's safety and performance.

## Development

```bash
# Run tests (220 unit tests)
cd rust-engine && cargo test

# Run benchmarks
cd rust-engine && cargo bench

# Build in debug mode
cd rust-engine && cargo build
```

## License

[MIT](LICENSE)
