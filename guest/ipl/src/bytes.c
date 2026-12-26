#include "bytes.h"

void bytes_copy(void *to, const void *from, uint32_t size)
{
	uint8_t *out = to;
	const uint8_t *in = from;

	while (size--)
		*out++ = *in++;
}

bool bytes_are_equal(const void *left, const void *right, uint32_t size)
{
	const uint8_t *a = left, *b = right;

	while (size--)
		if (*a++ != *b++)
			return false;
	return true;
}
