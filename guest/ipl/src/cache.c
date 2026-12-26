#include "cache.h"

#include <stdint.h>

enum { CACHE_SIZE = 16 << 10, LINE_SIZE = 64 };

/* Each cache has two ways. The second way needs the same work with a different address. */
void cache_empty(void)
{
	for (uint32_t at = 0x80000000; at < 0x80000000 + CACHE_SIZE; at += LINE_SIZE) {
		__asm__ volatile("cache 0x14, 0(%0)" :: "r"(at));
		__asm__ volatile("cache 0x04, 0(%0)" :: "r"(at));
	}
	__asm__ volatile("sync" ::: "memory");
}
