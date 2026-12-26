/* The two addresses of the main memory for the kernel. The IPL uses the one without cache. */
#ifndef ADDRESS_H
#define ADDRESS_H

#include <stdint.h>

enum { NO_CACHE = 0x20000000 };

static inline void *without_cache(uint32_t address)
{
	return (void *)(uintptr_t)(address | NO_CACHE);
}

static inline uint32_t with_cache(const void *at)
{
	return (uint32_t)(uintptr_t)at & ~(uint32_t)NO_CACHE;
}

#endif
