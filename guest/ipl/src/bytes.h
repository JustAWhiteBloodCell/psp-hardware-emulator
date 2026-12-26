/* Numbers and copies for data with no alignment. */
#ifndef BYTES_H
#define BYTES_H

#include <stdbool.h>
#include <stdint.h>

static inline uint32_t bytes_16(const uint8_t *at)
{
	return at[0] | at[1] << 8;
}

static inline uint32_t bytes_32(const uint8_t *at)
{
	return bytes_16(at) | bytes_16(at + 2) << 16;
}

void bytes_copy(void *to, const void *from, uint32_t size);
bool bytes_are_equal(const void *left, const void *right, uint32_t size);

/* The compiler also calls these two functions. */
void *memcpy(void *to, const void *from, __SIZE_TYPE__ size);
void *memset(void *to, int value, __SIZE_TYPE__ size);

#endif
