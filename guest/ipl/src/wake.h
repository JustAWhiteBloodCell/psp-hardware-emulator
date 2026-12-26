/* The return from a sleep. See docs/hardware/wake-up-1.50.md */
#ifndef WAKE_H
#define WAKE_H

#include <stdbool.h>
#include <stdint.h>

enum { WAKE_SEED_SIZE = 8, WAKE_VALUES_SIZE = 84 };

/* The answers of syscon that the kernel needs. */
struct wake_answers {
	uint8_t status, reason, request, supply, battery_status;
	uint32_t clock, buttons, capacity, full_capacity;
};

/* `hidden` and `seed` are bytes 12 to 15 and 16 to 23 of the syscon scratchpad.
 * Gives 0 if the result cannot be an address of the kernel. */
uint32_t wake_address(uint32_t hidden, const uint8_t seed[WAKE_SEED_SIZE], const uint32_t fuse_id[2]);
/* Fills the structure for the kernel. `set_pll` is the address of a function. */
void wake_fill(uint32_t values[WAKE_VALUES_SIZE / 4], const struct wake_answers *answers, uint32_t set_pll);

#endif
