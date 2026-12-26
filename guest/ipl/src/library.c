/* The compiler calls these functions for a copy or a clear of a structure. */
#include "bytes.h"

void *memcpy(void *to, const void *from, __SIZE_TYPE__ size)
{
	bytes_copy(to, from, size);
	return to;
}

void *memset(void *to, int value, __SIZE_TYPE__ size)
{
	uint8_t *out = to;

	while (size--)
		*out++ = value;
	return to;
}
