/**
 * zsh-native-syntax FFI Contract
 *
 * C header defining the interface between the C zsh module (shim)
 * and the Rust highlighting engine (cdylib).
 *
 * Auto-generation: This header can be regenerated from Rust source
 * using cbindgen. Manual edits may be overwritten.
 */

#ifndef ZSH_NATIVE_SYNTAX_H
#define ZSH_NATIVE_SYNTAX_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ── Error Codes ─────────────────────────────────────────────── */

#define ZNSYN_OK                     0
#define ZNSYN_ERR_NULL_PTR          -1
#define ZNSYN_ERR_BUFFER_TOO_SMALL  -2
#define ZNSYN_ERR_INVALID_UTF8      -3
#define ZNSYN_ERR_PARSE_DEPTH       -4
#define ZNSYN_ERR_PANIC            -99

/* ── Token Kind Codes ────────────────────────────────────────── */
/* These values are the discriminant of the Rust TokenKind enum.  */
/* They map 1:1 to style keys (see data-model.md).                */

#define ZNSYN_TOKEN_UNKNOWN          0
#define ZNSYN_TOKEN_COMMAND          1
#define ZNSYN_TOKEN_BUILTIN          2
#define ZNSYN_TOKEN_ALIAS            3
#define ZNSYN_TOKEN_FUNCTION         4
#define ZNSYN_TOKEN_HASHED_COMMAND   5
#define ZNSYN_TOKEN_PRECOMMAND       6
#define ZNSYN_TOKEN_RESERVED_WORD    7
#define ZNSYN_TOKEN_COMMAND_SEP      8
#define ZNSYN_TOKEN_REDIRECTION      9
#define ZNSYN_TOKEN_SINGLE_QUOTED   10
#define ZNSYN_TOKEN_DOUBLE_QUOTED   11
#define ZNSYN_TOKEN_DOLLAR_QUOTED   12
#define ZNSYN_TOKEN_BACK_QUOTED     13
#define ZNSYN_TOKEN_GLOBBING        14
#define ZNSYN_TOKEN_COMMENT         15
#define ZNSYN_TOKEN_ASSIGN          16
#define ZNSYN_TOKEN_PATH            17
#define ZNSYN_TOKEN_DEFAULT         18
#define ZNSYN_TOKEN_ARG0            19
#define ZNSYN_TOKEN_SUFFIX_ALIAS    20
#define ZNSYN_TOKEN_GLOBAL_ALIAS    21
#define ZNSYN_TOKEN_AUTODIRECTORY   22
#define ZNSYN_TOKEN_BACK_QUOTED_DELIM  23
#define ZNSYN_TOKEN_SINGLE_QUOTED_UNCLOSED 24
#define ZNSYN_TOKEN_DOUBLE_QUOTED_UNCLOSED 25
#define ZNSYN_TOKEN_DOLLAR_QUOTED_UNCLOSED 26
#define ZNSYN_TOKEN_CMD_SUBSTITUTION      27
#define ZNSYN_TOKEN_CMD_SUBST_DELIM       28
#define ZNSYN_TOKEN_PROC_SUBSTITUTION     29
#define ZNSYN_TOKEN_PROC_SUBST_DELIM      30
#define ZNSYN_TOKEN_DOLLAR_DOUBLE_QUOTED  31
#define ZNSYN_TOKEN_BACK_DOUBLE_QUOTED    32
#define ZNSYN_TOKEN_BACK_DOLLAR_QUOTED    33
#define ZNSYN_TOKEN_RC_QUOTE              34
#define ZNSYN_TOKEN_HISTORY_EXPANSION     35
#define ZNSYN_TOKEN_SINGLE_HYPHEN_OPT     36
#define ZNSYN_TOKEN_DOUBLE_HYPHEN_OPT     37
#define ZNSYN_TOKEN_PATH_PREFIX           38
#define ZNSYN_TOKEN_NAMED_FD              39
#define ZNSYN_TOKEN_NUMERIC_FD            40
#define ZNSYN_TOKEN_ARITHMETIC_EXP        41
#define ZNSYN_TOKEN_BACK_QUOTED_UNCLOSED  42
/* Feature 003: Extended theme section tokens */
#define ZNSYN_TOKEN_BRACKET_LEVEL_1       45
#define ZNSYN_TOKEN_BRACKET_LEVEL_2       46
#define ZNSYN_TOKEN_BRACKET_LEVEL_3       47
#define ZNSYN_TOKEN_PAIRED_BRACKET        48
#define ZNSYN_TOKEN_FOR_VAR               49
#define ZNSYN_TOKEN_FOR_NUM               50
#define ZNSYN_TOKEN_FOR_OPER              51
#define ZNSYN_TOKEN_FOR_SEP               52
#define ZNSYN_TOKEN_CASE_INPUT            53
#define ZNSYN_TOKEN_CASE_PARENTHESES      54
#define ZNSYN_TOKEN_CASE_CONDITION        55
#define ZNSYN_TOKEN_MATH_VAR              56
#define ZNSYN_TOKEN_MATH_NUM              57
#define ZNSYN_TOKEN_MATH_ERR              58
#define ZNSYN_TOKEN_HERE_STRING_TRI       59
#define ZNSYN_TOKEN_HERE_STRING_TEXT       60
#define ZNSYN_TOKEN_HERE_STRING_VAR       61
#define ZNSYN_TOKEN_SINGLE_SQ_BRACKET     62
#define ZNSYN_TOKEN_DOUBLE_SQ_BRACKET     63
#define ZNSYN_TOKEN_DOUBLE_PAREN          64
#define ZNSYN_TOKEN_GLOBBING_EXT          65
#define ZNSYN_TOKEN_VARIABLE              66
#define ZNSYN_TOKEN_ASSIGN_ARRAY_BRACKET  67
#define ZNSYN_TOKEN_PARAM_VAR             68
#define ZNSYN_TOKEN_PARAM_OPER            69
#define ZNSYN_TOKEN_PARAM_DEFAULT         70
/* Feature 004: Token completion & path highlighting */
#define ZNSYN_TOKEN_PATH_TILDE            71

/* ── Command Classification Codes ────────────────────────────── */
/* Returned by the command_classifier callback.                    */

#define ZNSYN_CMD_UNKNOWN    0
#define ZNSYN_CMD_BUILTIN    1
#define ZNSYN_CMD_EXTERNAL   2
#define ZNSYN_CMD_FUNCTION   3
#define ZNSYN_CMD_ALIAS      4
#define ZNSYN_CMD_RESERVED   5
#define ZNSYN_CMD_PRECOMMAND 6
#define ZNSYN_CMD_HASHED     7

/* ── Data Types ──────────────────────────────────────────────── */

/**
 * A single highlight region, returned by the Rust engine.
 * Offsets are byte positions into the UTF-8 buffer.
 */
typedef struct {
    uint32_t start;     /* Start byte offset (inclusive) */
    uint32_t end;       /* End byte offset (exclusive) */
    uint8_t  style;     /* TokenKind discriminant */
} znsyn_region_t;

/**
 * Callback for classifying command words.
 * The C shim implements this using zsh's hash tables.
 *
 * @param name      Pointer to the command name (UTF-8, NOT null-terminated)
 * @param name_len  Length of the command name in bytes
 * @return          One of ZNSYN_CMD_* codes
 */
typedef uint8_t (*znsyn_command_classifier_t)(
    const uint8_t *name,
    size_t name_len
);

/**
 * Callback for checking path existence.
 * The C shim implements this using access(2) or stat(2).
 *
 * @param path      Pointer to the path (UTF-8, NOT null-terminated)
 * @param path_len  Length of the path in bytes
 * @return          1 if path exists, 0 if not
 */
typedef uint8_t (*znsyn_path_checker_t)(
    const uint8_t *path,
    size_t path_len
);

/** Opaque engine handle. */
typedef struct znsyn_engine znsyn_engine_t;

/* ── Engine Lifecycle ────────────────────────────────────────── */

/**
 * Create a new highlighting engine.
 * Call once in boot_(). The engine pre-allocates internal buffers.
 *
 * @param classifier  Command classification callback (must not be NULL)
 * @param path_check  Path existence callback (must not be NULL)
 * @return            Engine handle, or NULL on failure
 */
znsyn_engine_t *znsyn_engine_new(
    znsyn_command_classifier_t classifier,
    znsyn_path_checker_t path_check
);

/**
 * Destroy an engine and free all associated memory.
 * Call once in cleanup_(). Safe to call with NULL.
 *
 * @param engine  Engine handle (may be NULL)
 */
void znsyn_engine_free(znsyn_engine_t *engine);

/* ── Highlighting ────────────────────────────────────────────── */

/**
 * Highlight a command line buffer.
 *
 * The engine tokenizes the buffer and writes highlight regions
 * to the caller-provided output array. If the output array is
 * too small, returns ZNSYN_ERR_BUFFER_TOO_SMALL and writes the
 * required capacity to *out_len.
 *
 * @param engine      Engine handle (must not be NULL)
 * @param buffer      UTF-8 encoded command line (must not be NULL if len > 0)
 * @param buffer_len  Length of buffer in bytes
 * @param out         Caller-allocated array for results
 * @param out_cap     Capacity of out array (number of znsyn_region_t slots)
 * @param out_len     [out] Number of regions written (or required capacity on -2)
 * @return            ZNSYN_OK on success, or an error code
 */
int znsyn_engine_highlight(
    znsyn_engine_t *engine,
    const uint8_t *buffer,
    size_t buffer_len,
    znsyn_region_t *out,
    size_t out_cap,
    size_t *out_len,
    uint32_t cursor_pos
);

/* ── Style Configuration ─────────────────────────────────────── */

/**
 * Set a custom style for a token kind.
 * Call after engine_new, before first highlight (or anytime to update).
 *
 * @param engine      Engine handle
 * @param token_kind  One of ZNSYN_TOKEN_* codes
 * @param style_spec  Style specification string (e.g., "fg=green,bold"), null-terminated
 * @return            ZNSYN_OK on success, or an error code
 */
int znsyn_engine_set_style(
    znsyn_engine_t *engine,
    uint8_t token_kind,
    const char *style_spec
);

/* ── Theme & LS_COLORS ───────────────────────────────────────── */

/**
 * Load an INI theme file. Parses content, applies styles, populates
 * extension map. Call AFTER load_lscolors (INI overrides LS_COLORS).
 *
 * @param engine       Engine handle
 * @param content      INI file content bytes
 * @param content_len  Length of content in bytes
 * @return             ZNSYN_OK on success
 */
int znsyn_engine_load_theme_ini(
    znsyn_engine_t *engine,
    const uint8_t *content,
    size_t content_len
);

/**
 * Load LS_COLORS extension map. Call BEFORE load_theme_ini.
 *
 * @param engine    Engine handle
 * @param lscolors  LS_COLORS string (null-terminated or length-bounded)
 * @param len       Length of lscolors string
 * @return          ZNSYN_OK on success
 */
int znsyn_engine_load_lscolors(
    znsyn_engine_t *engine,
    const char *lscolors,
    size_t len
);

/**
 * Resolve extension style. Returns pre-formatted style string or NULL.
 * Returned pointer valid until next load_theme_ini or load_lscolors.
 *
 * @param engine    Engine handle
 * @param ext       Extension string (no leading dot, NOT null-terminated)
 * @param ext_len   Length of extension string
 * @return          Style string (e.g. "fg=30,bold") or NULL
 */
const char *znsyn_engine_resolve_ext_style(
    znsyn_engine_t *engine,
    const uint8_t *ext,
    size_t ext_len
);

/**
 * Get the resolved style string for a token kind.
 * Returns the effective style after all loading (defaults, INI, LS_COLORS,
 * custom array). Pointer valid for the lifetime of the engine.
 *
 * @param engine      Engine handle
 * @param token_kind  One of ZNSYN_TOKEN_* codes
 * @return            Null-terminated style string, or NULL on error
 */
const char *znsyn_engine_get_style_str(
    znsyn_engine_t *engine,
    uint8_t token_kind
);

/* ── Token Kind Codes (new) ─────────────────────────────────── */

#define ZNSYN_TOKEN_PATH_SEPARATOR  43
#define ZNSYN_TOKEN_PATH_TO_DIR     44
#define ZNSYN_NUM_TOKEN_KINDS       72

/* ── Path checker return values ─────────────────────────────── */

#define ZNSYN_PATH_NOT_FOUND  0
#define ZNSYN_PATH_FILE       1
#define ZNSYN_PATH_DIRECTORY  2

/* ── Diagnostics ─────────────────────────────────────────────── */

/**
 * Get the last error message (thread-local).
 * Returns NULL if no error. Pointer is valid until the next
 * FFI call on the same thread.
 *
 * @return  Error message string, or NULL
 */
const char *znsyn_last_error(void);

/**
 * Get the library version string.
 *
 * @return  Null-terminated version string (e.g., "0.1.0")
 */
const char *znsyn_version(void);

#ifdef __cplusplus
}
#endif

#endif /* ZSH_NATIVE_SYNTAX_H */
