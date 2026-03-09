#ifndef COMMAND_CLASSIFY_H
#define COMMAND_CLASSIFY_H

#include <stddef.h>
#include <stdint.h>

/**
 * Classify a command word using zsh's hash tables.
 *
 * Lookup order: reswdtab → aliastab → shfunctab → builtintab → cmdnamtab
 *
 * @param name      Pointer to the command name (NOT null-terminated)
 * @param name_len  Length of the command name in bytes
 * @return          One of ZNSYN_CMD_* codes
 */
uint8_t classify_command(const uint8_t *name, size_t name_len);

/**
 * Check if a filesystem path exists and its type.
 *
 * @param path      Pointer to the path (NOT null-terminated)
 * @param path_len  Length of the path in bytes
 * @return          0 = not found, 1 = file/other, 2 = directory
 */
uint8_t check_path_exists(const uint8_t *path, size_t path_len);

#endif /* COMMAND_CLASSIFY_H */
