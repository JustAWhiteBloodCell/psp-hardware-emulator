/* The compiler calls these functions, and the programs do not use a C library. */
#include <stddef.h>

void *memset(void *start, int value, size_t size)
{
	volatile char *bytes = start;

	while (size--)
		*bytes++ = value;
	return start;
}

void *memcpy(void *restrict target, const void *restrict source, size_t size)
{
	volatile char *to = target;
	const char *from = source;

	while (size--)
		*to++ = *from++;
	return target;
}
