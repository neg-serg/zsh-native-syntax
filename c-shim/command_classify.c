/**
 * Command classification via zsh hash tables.
 *
 * This file implements the callbacks that the Rust engine calls
 * to classify command words and check path existence.
 */

#define MODULE
#define IMPORTING_MODULE_zshQsmain 1
#include "zsh.mdh"

#include "zsh_native_syntax.h"
#include "command_classify.h"

#include <unistd.h>
#include <string.h>
#include <limits.h>
#include <sys/stat.h>
#include <pwd.h>

/**
 * Classify a command word using zsh's hash tables.
 *
 * The name is NOT null-terminated, so we copy it to a stack buffer
 * and null-terminate it before passing to gethashnode().
 *
 * Lookup order matches zsh-syntax-highlighting:
 *   precommand → reserved words → aliases → functions → builtins → external
 */
uint8_t classify_command(const uint8_t *name, size_t name_len)
{
    char buf[PATH_MAX];

    if (!name || name_len == 0 || name_len >= sizeof(buf))
        return ZNSYN_CMD_UNKNOWN;

    /* Copy to stack buffer and null-terminate */
    memcpy(buf, name, name_len);
    buf[name_len] = '\0';

    /* Check precommand modifiers first */
    {
        static const char *precommands[] = {
            "builtin", "command", "exec", "noglob", "nocorrect",
            "pkexec", "sudo", "doas", NULL
        };
        const char **p;
        for (p = precommands; *p; p++) {
            if (strcmp(buf, *p) == 0)
                return ZNSYN_CMD_PRECOMMAND;
        }
    }

    /* Reserved words */
    if (reswdtab && gethashnode(reswdtab, buf))
        return ZNSYN_CMD_RESERVED;

    /* Aliases */
    if (aliastab && gethashnode(aliastab, buf))
        return ZNSYN_CMD_ALIAS;

    /* Shell functions */
    if (shfunctab && gethashnode(shfunctab, buf))
        return ZNSYN_CMD_FUNCTION;

    /* Builtins */
    if (builtintab && gethashnode(builtintab, buf))
        return ZNSYN_CMD_BUILTIN;

    /* External commands (hashed or PATH lookup) */
    if (cmdnamtab && gethashnode(cmdnamtab, buf))
        return ZNSYN_CMD_HASHED;

    /* Try PATH lookup for unhashed commands.
     * findcmd with docopy=0 returns arg0 itself (stack ptr), not a copy.
     * Do NOT free the return value. */
    if (findcmd(buf, 0, 0))
        return ZNSYN_CMD_EXTERNAL;

    return ZNSYN_CMD_UNKNOWN;
}

/**
 * Check if a filesystem path exists and what type it is.
 *
 * The path is NOT null-terminated, so we copy it to a stack buffer
 * and null-terminate it before calling stat(2).
 *
 * @return 0 = not found, 1 = file/other, 2 = directory
 */
uint8_t check_path_exists(const uint8_t *path, size_t path_len)
{
    char buf[PATH_MAX];
    char expanded[PATH_MAX];
    struct stat st;
    const char *resolved;

    if (!path || path_len == 0 || path_len >= sizeof(buf))
        return 0;

    memcpy(buf, path, path_len);
    buf[path_len] = '\0';

    resolved = buf;

    /* Expand tilde: ~/... or ~user/... */
    if (buf[0] == '~') {
        const char *home = NULL;
        size_t home_len;
        const char *rest;   /* part after ~ or ~user */

        if (buf[1] == '/' || buf[1] == '\0') {
            /* ~/... — current user */
            home = getenv("HOME");
            rest = buf + 1;
        } else {
            /* ~user/... */
            char *slash = strchr(buf + 1, '/');
            char user[256];
            size_t ulen;
            struct passwd *pw;

            if (slash) {
                ulen = (size_t)(slash - buf - 1);
                rest = slash;
            } else {
                ulen = strlen(buf + 1);
                rest = buf + 1 + ulen;
            }
            if (ulen > 0 && ulen < sizeof(user)) {
                memcpy(user, buf + 1, ulen);
                user[ulen] = '\0';
                pw = getpwnam(user);
                if (pw)
                    home = pw->pw_dir;
            }
        }

        if (home) {
            home_len = strlen(home);
            if (home_len + strlen(rest) < sizeof(expanded)) {
                memcpy(expanded, home, home_len);
                strcpy(expanded + home_len, rest);
                resolved = expanded;
            }
        }
    }

    if (stat(resolved, &st) != 0)
        return 0;

    return S_ISDIR(st.st_mode) ? 2 : 1;
}
