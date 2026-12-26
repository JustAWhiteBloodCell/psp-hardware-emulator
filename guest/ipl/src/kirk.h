/* The hardware for the encryption. See docs/hardware/kirk.md
 * All memory of a command must be in the main memory, at an uncached address. */
#ifndef KIRK_H
#define KIRK_H

#include <stdbool.h>
#include <stdint.h>

enum { KIRK_HASH_SIZE = 20, KIRK_HASH_HEADER = 4, KIRK_KEY_HEADER = 20 };

void kirk_start(void);
/* Examines and decrypts a signed block. */
bool kirk_decrypt_block(void *to, const void *from);
/* The first 20 bytes of `data` are space for the header of the command. */
bool kirk_decrypt_with_key(void *to, uint8_t *data, uint32_t size, uint32_t key);
/* The first 4 bytes of `data` are space for the header of the command. */
bool kirk_hash(void *to, uint8_t *data, uint32_t size);

#endif
