/**
 * zsh-native-syntax module — C shim
 *
 * Provides the six zsh module entry points and integrates the Rust
 * highlighting engine with zsh's ZLE (line editor).
 *
 * Integration strategy:
 *   - Registers a builtin `_znsyn_highlight` that reads BUFFER and
 *     sets _znsyn_regions (a regular array variable)
 *   - A zsh wrapper widget copies _znsyn_regions to region_highlight
 *   - Avoids direct ZLE C API / special parameter dependencies
 */

/* Must define MODULE and import main module before zsh headers */
#define MODULE
#define IMPORTING_MODULE_zshQsmain 1
#include "zsh.mdh"

#include "zsh_native_syntax.h"
#include "command_classify.h"

#include <string.h>
#include <stdlib.h>
#include <stdio.h>
#include <sys/stat.h>

/* ── Global state ────────────────────────────────────────────── */

static znsyn_engine_t *g_engine = NULL;

/* Pre-allocated output buffer for highlight regions */
#define REGION_BUF_CAP 512
static znsyn_region_t g_regions[REGION_BUF_CAP];

/* Style strings are now managed by the Rust engine (queried via
 * znsyn_engine_get_style_str). The engine handles defaults, INI theme,
 * LS_COLORS, and ZSH_NATIVE_SYNTAX_STYLES array overrides. */

/* ── Builtin: _znsyn_highlight ───────────────────────────────── */

/**
 * The highlighting builtin. Called from a zle widget function.
 * Reads the BUFFER parameter, calls Rust engine, sets _znsyn_regions.
 * The zsh wrapper widget copies _znsyn_regions to region_highlight.
 */
static int
bin_znsyn_highlight(UNUSED(char *name), UNUSED(char **argv),
                    UNUSED(Options ops), UNUSED(int func))
{
    char *buffer;
    size_t buf_len;
    size_t out_len = 0;
    int rc;
    size_t i;
    char **arr;
    uint32_t cursor_pos = UINT32_MAX;

    if (!g_engine)
        return 1;

    /* Read BUFFER parameter (set by ZLE) */
    buffer = getsparam("BUFFER");
    if (!buffer || !*buffer)
        return 0;

    buf_len = strlen(buffer);

    /* Read CURSOR parameter for paired-bracket matching */
    {
        zlong cval = getiparam("CURSOR");
        if (cval >= 0 && (size_t)cval <= buf_len)
            cursor_pos = (uint32_t)cval;
    }

    /* Call the Rust engine */
    rc = znsyn_engine_highlight(
        g_engine,
        (const uint8_t *)buffer,
        buf_len,
        g_regions,
        REGION_BUF_CAP,
        &out_len,
        cursor_pos
    );

    if (rc != ZNSYN_OK || out_len == 0)
        return 0;

    /* Build region_highlight array.
     * Format: "START END STYLE_SPEC memo=zsh-native-syntax"
     */
    arr = (char **)zshcalloc((out_len + 1) * sizeof(char *));

    for (i = 0; i < out_len; i++) {
        uint8_t style_idx = g_regions[i].style;
        const char *style_str;
        char entry[256];

        /* Query engine for effective style (includes defaults, INI, custom) */
        style_str = znsyn_engine_get_style_str(g_engine, style_idx);
        if (!style_str)
            style_str = "none";

        /* Extension post-processing: for Default-styled argument regions,
         * check if the word has a file extension with a known style. */
        if (style_idx == ZNSYN_TOKEN_DEFAULT && buffer) {
            uint32_t rs = g_regions[i].start;
            uint32_t re = g_regions[i].end;
            if (re > rs && re <= buf_len) {
                /* Find last '.' in the word */
                const char *word = buffer + rs;
                size_t wlen = re - rs;
                const char *dot = NULL;
                size_t j;
                for (j = wlen; j > 0; j--) {
                    if (word[j - 1] == '.') {
                        dot = word + j - 1;
                        break;
                    }
                    if (word[j - 1] == '/') break;
                }
                if (dot && dot + 1 < word + wlen) {
                    const char *ext = dot + 1;
                    size_t ext_len = (word + wlen) - ext;
                    const char *ext_style = znsyn_engine_resolve_ext_style(
                        g_engine, (const uint8_t *)ext, ext_len);
                    if (ext_style)
                        style_str = ext_style;
                }
            }
        }

        snprintf(entry, sizeof(entry), "%u %u %s memo=zsh-native-syntax",
                 (unsigned)g_regions[i].start,
                 (unsigned)g_regions[i].end,
                 style_str);

        arr[i] = ztrdup(entry);
    }
    arr[out_len] = NULL;

    /* Set _znsyn_regions — the zsh wrapper copies this to region_highlight */
    setaparam("_znsyn_regions", arr);

    return 0;
}

static struct builtin bintab[] = {
    BUILTIN("_znsyn_highlight", 0, bin_znsyn_highlight, 0, 0, 0, NULL, NULL),
};

/* ── Style configuration ─────────────────────────────────────── */

/**
 * Read custom styles from ZSH_NATIVE_SYNTAX_STYLES associative array.
 */
static void load_custom_styles(void)
{
    Param pm;
    HashTable ht;
    int i;
    HashNode hn;

    static const struct { const char *key; uint8_t code; } style_map[] = {
        {"unknown-token", 0}, {"command", 1}, {"builtin", 2},
        {"alias", 3}, {"function", 4}, {"hashed-command", 5},
        {"precommand", 6}, {"reserved-word", 7},
        {"commandseparator", 8}, {"redirection", 9},
        {"single-quoted-argument", 10}, {"double-quoted-argument", 11},
        {"dollar-quoted-argument", 12}, {"back-quoted-argument", 13},
        {"globbing", 14}, {"comment", 15}, {"assign", 16},
        {"path", 17}, {"default", 18}, {"arg0", 19},
        {"suffix-alias", 20}, {"global-alias", 21},
        {"back-quoted-argument-delimiter", 23},
        {"command-substitution-delimiter", 28},
        {"process-substitution-delimiter", 30},
        {"dollar-double-quoted-argument", 31},
        {"back-double-quoted-argument", 32},
        {"back-dollar-quoted-argument", 33},
        {"history-expansion", 35},
        {"single-hyphen-option", 36},
        {"double-hyphen-option", 37},
        {"pathseparator", 43},
        {"path-to-dir", 44},
        /* Feature 003: Extended theme section tokens */
        {"bracket-level-1", 45}, {"bracket-level-2", 46},
        {"bracket-level-3", 47}, {"paired-bracket", 48},
        {"forvar", 49}, {"fornum", 50},
        {"foroper", 51}, {"forsep", 52},
        {"case-input", 53}, {"case-parentheses", 54},
        {"case-condition", 55},
        {"mathvar", 56}, {"mathnum", 57}, {"matherr", 58},
        {"here-string-tri", 59}, {"here-string-text", 60},
        {"here-string-var", 61},
        {"single-sq-bracket", 62}, {"double-sq-bracket", 63},
        {"double-paren", 64},
        {"globbing-ext", 65}, {"variable", 66},
        {"assign-array-bracket", 67},
        {"paramvar", 68}, {"paramoper", 69}, {"paramdefault", 70},
        /* Feature 004: path-tilde */
        {"path-tilde", 71},
        {NULL, 0}
    };

    if (!g_engine || !paramtab)
        return;

    pm = (Param)gethashnode(paramtab, "ZSH_NATIVE_SYNTAX_STYLES");
    if (!pm || !(pm->node.flags & PM_HASHED))
        return;

    ht = pm->gsu.h->getfn(pm);
    if (!ht)
        return;

    for (i = 0; i < ht->hsize; i++) {
        for (hn = ht->nodes[i]; hn; hn = hn->next) {
            const char *key = hn->nam;
            Param val_pm = (Param)hn;
            const char *val;
            int j;

            /* PM_SCALAR is 0, so we must use PM_TYPE() to check the type */
            if (PM_TYPE(val_pm->node.flags) != PM_SCALAR)
                continue;
            val = val_pm->gsu.s->getfn(val_pm);
            if (!val)
                continue;

            for (j = 0; style_map[j].key; j++) {
                if (strcmp(key, style_map[j].key) == 0) {
                    znsyn_engine_set_style(g_engine, style_map[j].code, val);
                    break;
                }
            }
        }
    }
}

/* ── Features ────────────────────────────────────────────────── */

static struct features module_features = {
    bintab, sizeof(bintab) / sizeof(*bintab),
    NULL, 0,
    NULL, 0,
    NULL, 0,
    0
};

/* ── Module entry points ─────────────────────────────────────── */

/**/
int
setup_(UNUSED(Module m))
{
    return 0;
}

/**/
int
features_(Module m, char ***features)
{
    *features = featuresarray(m, &module_features);
    return 0;
}

/**/
int
enables_(Module m, int **enables)
{
    return handlefeatures(m, &module_features, enables);
}

/* ── Theme loading helpers ────────────────────────────────────── */

/**
 * Load LS_COLORS from environment into the engine's extension map.
 * Called BEFORE INI loading so INI takes precedence.
 */
static void load_lscolors(void)
{
    const char *lsc;

    if (!g_engine)
        return;

    lsc = getenv("LS_COLORS");
    if (!lsc || !*lsc)
        return;

    znsyn_engine_load_lscolors(g_engine, lsc, strlen(lsc));
}

/**
 * Load INI theme file from XDG config directory.
 * Path: $XDG_CONFIG_HOME/zsh-native-syntax/theme.ini
 * Falls back to $HOME/.config/zsh-native-syntax/theme.ini
 */
static void load_theme_ini(void)
{
    char path[PATH_MAX];
    const char *config_home;
    FILE *fp;
    struct stat st;
    uint8_t *buf;
    size_t nread;

    if (!g_engine)
        return;

    config_home = getenv("XDG_CONFIG_HOME");
    if (config_home && *config_home) {
        snprintf(path, sizeof(path), "%s/zsh-native-syntax/theme.ini", config_home);
    } else {
        const char *home = getenv("HOME");
        if (!home || !*home)
            return;
        snprintf(path, sizeof(path), "%s/.config/zsh-native-syntax/theme.ini", home);
    }

    fp = fopen(path, "r");
    if (!fp)
        return;

    if (fstat(fileno(fp), &st) != 0 || st.st_size <= 0) {
        fclose(fp);
        return;
    }

    buf = (uint8_t *)zalloc(st.st_size);
    if (!buf) {
        fclose(fp);
        return;
    }

    nread = fread(buf, 1, st.st_size, fp);
    fclose(fp);

    if (nread > 0) {
        znsyn_engine_load_theme_ini(g_engine, buf, nread);
    }

    zfree(buf, st.st_size);
}

/**/
int
boot_(UNUSED(Module m))
{
    /* Create the Rust highlighting engine */
    g_engine = znsyn_engine_new(classify_command, check_path_exists);
    if (!g_engine) {
        zwarnnam("zsh-native-syntax", "failed to create highlighting engine");
        return 1;
    }

    /* Load styles in precedence order:
     * 1. LS_COLORS (lowest for extensions)
     * 2. INI theme file (overrides LS_COLORS for extensions, sets base styles)
     * 3. ZSH_NATIVE_SYNTAX_STYLES array (highest, overrides everything)
     */
    load_lscolors();
    load_theme_ini();
    load_custom_styles();

    return 0;
}

/**/
int
cleanup_(Module m)
{
    /* Free the engine */
    if (g_engine) {
        znsyn_engine_free(g_engine);
        g_engine = NULL;
    }

    return setfeatureenables(m, &module_features, NULL);
}

/**/
int
finish_(UNUSED(Module m))
{
    return 0;
}
