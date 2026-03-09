# zsh-native-syntax

A native zsh module for real-time syntax highlighting, written in Rust with a thin C shim for ZLE integration. Replaces interpreted zsh-based highlighters with a compiled solution that runs **100-1000x faster**.

## Why?

Existing zsh syntax highlighters ([zsh-syntax-highlighting](https://github.com/zsh-users/zsh-syntax-highlighting), [fast-syntax-highlighting](https://github.com/zdharma-continuum/fast-syntax-highlighting)) are written in pure zsh script and suffer from 1-100ms latency due to interpreted execution. This project compiles the highlighting engine to native code, achieving sub-100&mu;s response times — imperceptible on every keystroke.

## Features

- **72 distinct token types** — commands, builtins, aliases, functions, paths, globs, strings, redirections, parameter expansions, math expressions, bracket matching, and more
- **Sub-100&mu;s latency** — highlighting completes in microseconds, not milliseconds
- **Rich path highlighting** — directories, path separators, and `~` tilde prefixes each get distinct colors
- **INI theme files** — compatible with [fast-syntax-highlighting](https://github.com/zdharma-continuum/fast-syntax-highlighting) theme format
- **LS_COLORS integration** — file extension colors from your `$LS_COLORS` apply automatically
- **Bracket matching** — rainbow bracket levels (3 depth levels) with cursor-aware paired bracket highlighting
- **Zero-configuration** — sensible defaults that work on both dark and light terminals
- **Drop-in style keys** — same style key names as zsh-syntax-highlighting for easy migration

### Supported Syntax

| Category | Elements |
|----------|----------|
| Commands | builtins, externals, functions, aliases, reserved words, precommands, hashed commands |
| Quoting | `'single'`, `"double"`, `` `backtick` ``, `$'dollar'` |
| Expansions | `$(command)`, `${parameter}`, `$((math))`, `$variable`, nested substitutions |
| Paths | directories, files, path separators, `~`/`~user` tilde, globbing, extended glob qualifiers `*(.)` |
| Redirections | `>`, `>>`, `<`, `>&`, numeric file descriptors (`2>&1`) |
| Control flow | `for`/`while`/`if`/`case`/`select` with contextual highlighting of loop variables, numeric items, case patterns |
| Assignments | `var=value`, `arr[idx]=value` with distinct bracket highlighting |
| Other | comments, history expansion (`!!`, `!$`), here-strings (`<<<`), options (`-f`, `--flag`), `^old^new` |

## Requirements

- **zsh** >= 5.9
- **Rust** toolchain (stable, for building)
- **C compiler** (gcc or clang)
- **zsh source headers** (fetched automatically, or point to your own)

## Installation

### Step 1: Build

```bash
git clone https://github.com/neg-serg/zsh-native-syntax.git
cd zsh-native-syntax

# Fetch zsh 5.9 headers (only needed once)
make fetch-zsh-headers

# Build Rust engine + C module
make
```

If you already have zsh source:

```bash
make ZSH_SRC=/path/to/zsh/Src
```

This produces `build/zsh_native_syntax.so`.

### Step 2: Install

```bash
# Install to zsh's module directory
make install
```

Or copy manually:

```bash
cp build/zsh_native_syntax.so $(zsh -c 'echo $module_path[1]')/
```

### Step 3: Enable

Add to your `~/.zshrc`:

```zsh
source /path/to/zsh-native-syntax/zsh-native-syntax.plugin.zsh
```

That's it. The plugin loads the module, registers the ZLE widget, and starts highlighting.

### Verify

Open a new terminal and type commands. You should see syntax highlighting on every keystroke. To verify the module loaded:

```zsh
zmodload | grep zsh_native_syntax
# Should output: zsh_native_syntax
```

## Configuration

### Style Customization

Override any token style via the `ZSH_NATIVE_SYNTAX_STYLES` associative array. Set these **before** sourcing the plugin:

```zsh
typeset -gA ZSH_NATIVE_SYNTAX_STYLES

# Commands
ZSH_NATIVE_SYNTAX_STYLES[command]="fg=green"
ZSH_NATIVE_SYNTAX_STYLES[builtin]="fg=green,bold"
ZSH_NATIVE_SYNTAX_STYLES[alias]="fg=cyan"
ZSH_NATIVE_SYNTAX_STYLES[function]="fg=blue,bold"
ZSH_NATIVE_SYNTAX_STYLES[reserved-word]="fg=yellow,bold"
ZSH_NATIVE_SYNTAX_STYLES[unknown-token]="fg=red,bold"
ZSH_NATIVE_SYNTAX_STYLES[precommand]="fg=magenta"

# Strings
ZSH_NATIVE_SYNTAX_STYLES[single-quoted-argument]="fg=yellow"
ZSH_NATIVE_SYNTAX_STYLES[double-quoted-argument]="fg=yellow"
ZSH_NATIVE_SYNTAX_STYLES[dollar-quoted-argument]="fg=yellow"
ZSH_NATIVE_SYNTAX_STYLES[back-quoted-argument]="fg=yellow,italic"

# Paths
ZSH_NATIVE_SYNTAX_STYLES[path]="fg=white"
ZSH_NATIVE_SYNTAX_STYLES[path-to-dir]="fg=white,bold"
ZSH_NATIVE_SYNTAX_STYLES[pathseparator]="fg=blue,bold"
ZSH_NATIVE_SYNTAX_STYLES[path-tilde]="fg=green"

# Options
ZSH_NATIVE_SYNTAX_STYLES[single-hyphen-option]="fg=cyan"
ZSH_NATIVE_SYNTAX_STYLES[double-hyphen-option]="fg=cyan"

# Operators
ZSH_NATIVE_SYNTAX_STYLES[commandseparator]="fg=cyan"
ZSH_NATIVE_SYNTAX_STYLES[redirection]="fg=yellow"
ZSH_NATIVE_SYNTAX_STYLES[globbing]="fg=magenta,bold"
ZSH_NATIVE_SYNTAX_STYLES[comment]="fg=244,italic"
ZSH_NATIVE_SYNTAX_STYLES[assign]="fg=white"

source /path/to/zsh-native-syntax.plugin.zsh
```

### Style Format

Style values are comma-separated attributes:

| Attribute | Examples |
|-----------|---------|
| Foreground | `fg=red`, `fg=30` (256-color), `fg=#ff8800` (true-color) |
| Background | `bg=blue`, `bg=19`, `bg=#1a1a2e` |
| Bold | `bold` |
| Italic | `italic` |
| Underline | `underline` |
| Standout | `standout` |
| Strikethrough | `strikethrough` |
| Reset | `none` |

Named colors: `black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `white`.

Examples: `fg=green,bold`, `fg=#87ceeb,italic`, `fg=30,bg=19,bold`.

### INI Theme Files

For comprehensive theming, use an INI file instead of individual style overrides:

```zsh
ZSH_NATIVE_SYNTAX_THEME="$HOME/.config/zsh/syntax-theme.ini"
source /path/to/zsh-native-syntax.plugin.zsh
```

INI theme format (compatible with fast-syntax-highlighting themes):

```ini
[base]
default = none
unknown-token = fg=red,bold
commandseparator = fg=cyan
redirection = fg=yellow
comment = fg=244,italic
here-string-tri = fg=yellow
here-string-text = fg=yellow
here-string-var = fg=green
exec-descriptor = fg=yellow,bold

[command-point]
builtin = fg=green,bold
command = fg=green
function = fg=blue,bold
alias = fg=cyan
reserved-word = fg=yellow,bold
precommand = fg=magenta
hashed-command = fg=green
suffix-alias = fg=cyan
global-alias = fg=cyan,bold
single-sq-bracket = fg=green,bold
double-sq-bracket = fg=green,bold
double-paren = fg=yellow

[arguments]
single-quoted-argument = fg=yellow
double-quoted-argument = fg=yellow
dollar-quoted-argument = fg=yellow
back-quoted-argument = fg=yellow,italic
single-hyphen-option = fg=cyan
double-hyphen-option = fg=cyan

[in-string]
back-dollar-quoted-argument = fg=cyan
back-or-dollar-double-quoted-argument = fg=cyan

[paths]
path = fg=white
pathseparator = fg=blue,bold
path-to-dir = fg=white,bold
path-tilde = fg=green
globbing = fg=magenta,bold
globbing-ext = fg=magenta

[brackets]
bracket-level-1 = fg=cyan,bold
bracket-level-2 = fg=green,bold
bracket-level-3 = fg=magenta,bold
paired-bracket = fg=white,bold

[math]
mathvar = fg=blue
mathnum = fg=magenta
matherr = fg=red,bold

[for-loop]
forvar = fg=white,bold
fornum = fg=magenta
foroper = fg=yellow
forsep = fg=cyan

[case]
case-input = fg=white
case-parentheses = fg=yellow
case-condition = fg=magenta

[param-expansion]
paramvar = fg=blue
paramoper = fg=yellow
paramdefault = fg=white

[other]
assign = fg=white
history-expansion = fg=blue,bold
variable = fg=blue
assign-array-bracket = fg=cyan

[file-extensions]
py = 30,bold
rs = 73,italic
tar = 61
gz = 61
zip = 61
```

### LS_COLORS

If `$LS_COLORS` is set, file extension colors are automatically extracted and applied to path highlighting. No configuration needed — it just works.

## All Style Keys

<details>
<summary>Complete list of 72 style keys (click to expand)</summary>

| Key | Description | Default |
|-----|-------------|---------|
| `unknown-token` | Unrecognized command | `fg=red,bold` |
| `command` | External command | `fg=green` |
| `builtin` | Shell builtin | `fg=green,bold` |
| `alias` | Alias | `fg=cyan` |
| `function` | Shell function | `fg=blue,bold` |
| `hashed-command` | Hashed command | `fg=green` |
| `precommand` | Precommand modifier (`command`, `exec`, etc.) | `fg=magenta` |
| `reserved-word` | Shell reserved word (`if`, `for`, etc.) | `fg=yellow,bold` |
| `commandseparator` | `\|`, `&&`, `;;`, etc. | `fg=cyan` |
| `redirection` | `>`, `>>`, `<`, etc. | `fg=yellow` |
| `single-quoted-argument` | `'...'` | `fg=yellow` |
| `double-quoted-argument` | `"..."` | `fg=yellow` |
| `dollar-quoted-argument` | `$'...'` | `fg=yellow` |
| `back-quoted-argument` | `` `...` `` | `fg=yellow,italic` |
| `globbing` | `*`, `?`, `[...]` | `fg=magenta,bold` |
| `comment` | `# ...` | `fg=244` |
| `assign` | `VAR=value` | `fg=white` |
| `path` | File path | `fg=white` |
| `default` | Default/unclassified | `none` |
| `arg0` | First argument | `fg=green` |
| `suffix-alias` | Suffix alias | `fg=cyan` |
| `global-alias` | Global alias | `fg=cyan,bold` |
| `dollar-double-quoted-argument` | `$var` inside `"..."` | `fg=cyan` |
| `back-double-quoted-argument` | `\x` inside `"..."` | `fg=cyan` |
| `back-dollar-quoted-argument` | `\x` inside `$'...'` | `fg=cyan` |
| `back-or-dollar-double-quoted-argument` | `$` or `\` inside `"..."` | `fg=cyan` |
| `command-substitution` | `$(...)` content | `fg=magenta` |
| `command-substitution-delimiter` | `$(` and `)` | `fg=magenta,bold` |
| `process-substitution` | `<(...)` / `>(...)` content | `fg=magenta` |
| `process-substitution-delimiter` | `<(` and `)` | `fg=magenta,bold` |
| `history-expansion` | `!!`, `!$`, etc. | `fg=blue,bold` |
| `single-hyphen-option` | `-f` | `fg=cyan` |
| `double-hyphen-option` | `--flag` | `fg=cyan` |
| `numeric-fd` | `2` in `2>&1` | `fg=yellow,bold` |
| `exec-descriptor` | Exec fd descriptor | `fg=yellow,bold` |
| `paired-bracket` | Bracket under cursor + its pair | `fg=white,bold` |
| `pathseparator` | `/` in paths | `fg=blue,bold` |
| `path-to-dir` | Directory component of path | `fg=white,bold` |
| `bracket-level-1` | First bracket nesting level | `fg=cyan,bold` |
| `bracket-level-2` | Second bracket nesting level | `fg=green,bold` |
| `bracket-level-3` | Third bracket nesting level | `fg=magenta,bold` |
| `forvar` | Loop variable in `for i` | `fg=white,bold` |
| `fornum` | Numeric item in `for i in 1 2 3` | `fg=magenta` |
| `foroper` | `in` keyword in for-loop | `fg=yellow` |
| `forsep` | For-loop separator | `fg=cyan` |
| `case-input` | Word after `case` | `fg=white` |
| `case-parentheses` | `)` in case pattern | `fg=yellow` |
| `case-condition` | Pattern in case clause | `fg=magenta` |
| `mathvar` | Variable in `$((...))` | `fg=blue` |
| `mathnum` | Number in `$((...))` | `fg=magenta` |
| `matherr` | Invalid token in math | `fg=red,bold` |
| `here-string-tri` | `<<<` operator | `fg=yellow` |
| `here-string-text` | Here-string content | `fg=yellow` |
| `here-string-var` | Variable in here-string | `fg=green` |
| `single-sq-bracket` | `[` command | `fg=green,bold` |
| `double-sq-bracket` | `[[` keyword | `fg=green,bold` |
| `double-paren` | `((` keyword | `fg=yellow` |
| `globbing-ext` | Extended glob qualifier `(.)` | `fg=magenta` |
| `variable` | `$VAR` reference | `fg=blue` |
| `assign-array-bracket` | `[idx]` in `arr[idx]=` | `fg=cyan` |
| `paramvar` | Variable in `${...}` | `fg=blue` |
| `paramoper` | Operator in `${var:-...}` | `fg=yellow` |
| `paramdefault` | Default value in `${var:-val}` | `fg=white` |
| `path-tilde` | `~` or `~user` in paths | `fg=green` |

</details>

## Architecture

```
zsh-native-syntax/
├── rust-engine/         # Rust syntax parsing engine (~4000 LOC)
│   └── src/
│       ├── parser.rs    # Recursive descent parser for zsh syntax
│       ├── tokens.rs    # 72 token type definitions with defaults & fallbacks
│       ├── engine.rs    # Highlighting engine with region output
│       ├── scanner.rs   # Zero-copy byte-level input scanner
│       ├── style.rs     # Style specification parser (SGR, F-Sy-H, named colors)
│       ├── theme.rs     # INI theme & LS_COLORS loader
│       ├── classifier.rs # Command type classification (FFI bridge)
│       └── lib.rs       # C ABI exports (extern "C" functions)
├── c-shim/              # Minimal C module for zsh integration (~500 LOC)
│   ├── module.c         # ZLE hooks, region_highlight bridge, theme loading
│   ├── command_classify.c # Command lookup via zsh hash tables
│   └── zsh_native_syntax.h # FFI interface definitions
├── tests/
│   └── integration/     # ZLE integration test scripts
├── Makefile             # Build orchestration (Rust + C)
└── zsh-native-syntax.plugin.zsh  # ZLE widget registration
```

**How it works**: The C shim registers a `zle-line-pre-redraw` hook. On every keystroke, it passes the current `BUFFER` to the Rust engine via FFI. The Rust parser tokenizes the input in a single pass and returns an array of `(start, end, style)` regions. The C shim converts these to `region_highlight` entries with `memo=zsh-native-syntax` tags for clean coexistence with other plugins.

Command type lookups (builtin, function, alias, external) use zsh's internal hash tables (`cmdnamtab`, `shfunctab`, `builtintab`, `aliastab`) via the C shim — no subprocess calls.

## Development

```bash
# Run tests (220 unit tests)
cd rust-engine && cargo test

# Run benchmarks
cd rust-engine && cargo bench

# Build debug
cd rust-engine && cargo build

# Build release + C module
make
```

## Comparison

| Feature | zsh-native-syntax | zsh-syntax-highlighting | fast-syntax-highlighting |
|---------|:-:|:-:|:-:|
| Latency | <100&mu;s | 1-100ms | 1-50ms |
| Token types | 72 | ~20 | ~40 |
| Path sub-highlighting | Yes | No | Partial |
| Bracket matching | Yes (rainbow) | No | Yes |
| INI themes | Yes | No | Yes |
| LS_COLORS | Yes | No | Yes |
| Math expression parsing | Yes | No | Partial |
| Parameter expansion parsing | Yes | Partial | Partial |

## License

[MIT](LICENSE)
