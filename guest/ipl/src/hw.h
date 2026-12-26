/* The access to the registers. The tests on the host replace hw.c. */
#ifndef HW_H
#define HW_H

#include <stdint.h>

uint32_t hw_read(uint32_t physical_address);
void hw_write(uint32_t physical_address, uint32_t value);
/* Waits until all writes are complete. */
void hw_sync(void);

static inline void hw_set(uint32_t physical_address, uint32_t bits)
{
	hw_write(physical_address, hw_read(physical_address) | bits);
}

#endif
