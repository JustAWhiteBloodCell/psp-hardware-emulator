#include "port.h"

enum { UNCACHED = 0xA0000000 };

static volatile uint16_t *cpu_pointer(uint32_t physical_address)
{
	return (volatile uint16_t *)(UNCACHED + physical_address);
}

uint32_t port_read_16(uint32_t physical_address)
{
	return *cpu_pointer(physical_address);
}

void port_write_16(uint32_t physical_address, uint32_t value)
{
	*cpu_pointer(physical_address) = value;
}

uint32_t port_ticks(void)
{
	uint32_t ticks;

	__asm__ volatile("mfc0 %0, $9" : "=r"(ticks));
	return ticks;
}
