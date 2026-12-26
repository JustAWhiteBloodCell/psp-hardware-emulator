/* The caches of the CPU. See docs/hardware/cpu.md#cache */
#ifndef CACHE_H
#define CACHE_H

/* Writes all changed data to the memory, and makes the two caches empty. */
void cache_empty(void);

#endif
