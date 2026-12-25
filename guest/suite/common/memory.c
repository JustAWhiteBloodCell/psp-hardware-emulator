/* The compiler calls this function, and the programs do not use a C library. */
#include <stddef.h>

void *memset(void *start, int value, size_t size)
{
	volatile char *bytes = start;

	while (size--)
		*bytes++ = value;
	return start;
}
