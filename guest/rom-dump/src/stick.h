/* One sector at a time, in serial mode. See docs/hardware/memory-stick.md */
#ifndef STICK_H
#define STICK_H

#include <stdbool.h>
#include <stdint.h>

enum { SECTOR_WORDS = 128 };

/* Gives false if no stick answers. Syscon must supply the power first. */
bool stick_start(void);
bool stick_read(uint32_t sector, uint32_t *words);
/* Only area.c calls this function. */
bool stick_write(uint32_t sector, const uint32_t *words);

#endif
