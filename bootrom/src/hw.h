// The only access to the hardware. The host tests replace hw.c.
#ifndef HW_H
#define HW_H

#include <stdint.h>

uint32_t hw_read(uint32_t physical_address);
void hw_write(uint32_t physical_address, uint32_t value);
// For the registers with 16 bits.
uint32_t hw_read16(uint32_t physical_address);
void hw_write16(uint32_t physical_address, uint32_t value);
// Uses the address without a change, because the IPL header supplies it.
void hw_store(uint32_t cpu_address, uint32_t value);
void hw_delay(uint32_t loops);
void hw_sync(void);
// Returns only if the IPL returns, with the checksum that the IPL kept.
uint32_t hw_call_ipl(uint32_t entry_point, uint32_t checksum);

#endif
