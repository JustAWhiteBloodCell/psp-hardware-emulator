#include "hw.h"

enum { UNCACHED = 0xA0000000 };

static volatile uint32_t *cpu_pointer(uint32_t physical_address)
{
	return (volatile uint32_t *)(UNCACHED + physical_address);
}

uint32_t hw_read(uint32_t physical_address)
{
	return *cpu_pointer(physical_address);
}

void hw_write(uint32_t physical_address, uint32_t value)
{
	*cpu_pointer(physical_address) = value;
}

void hw_sync(void)
{
	__asm__ volatile("sync" ::: "memory");
}
