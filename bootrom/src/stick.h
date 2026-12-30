#ifndef STICK_H
#define STICK_H

#include <stdint.h>

// The two functions try again after each error, with no limit. The error code tells it.
void stick_start(void);
// Reads an IPL block to the block buffer.
void stick_read_block(uint32_t block);

#endif
