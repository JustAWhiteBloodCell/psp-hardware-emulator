#ifndef KIRK_H
#define KIRK_H

#include <stdbool.h>

// Decrypts the block buffer in its location. Returns false if there is an error.
bool kirk_decrypt_block(void);

#endif
