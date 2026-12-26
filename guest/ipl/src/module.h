/* Decrypts a module. See docs/formats/psp-module.md */
#ifndef MODULE_H
#define MODULE_H

#include <stdint.h>

enum module_error {
	MODULE_OK, MODULE_HAS_NO_HEADER, MODULE_HAS_NO_TABLE, MODULE_HAS_WRONG_HASH,
	MODULE_HAS_WRONG_KEY, MODULE_HAS_WRONG_DATA,
};

/* Changes the file. The two addresses are uncached, and the file starts at 16 bytes. */
enum module_error module_decrypt(uint8_t *file, uint8_t *program, uint32_t *size);

#endif
