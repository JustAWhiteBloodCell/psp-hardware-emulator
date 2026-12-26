/* The clock of the CPU after a sleep. See docs/own-ipl.md#return-from-sleep */
#ifndef PLL_H
#define PLL_H

#include <stdint.h>

/* The kernel calls this with the index from before the sleep. */
void pll_set(uint32_t index);

#endif
