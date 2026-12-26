/* Shows each write of the start of the main memory. The registers keep their values. */
#include <stdio.h>

#include "../src/hw.h"
#include "../src/memory.h"
#include "../src/registers.h"

enum { BUSY_READS = 3, IS_BUSY = 1 << 16, REGISTERS = 0x12 };

static uint32_t values[REGISTERS], clock_enable = 0x6000;
static int busy_reads;

static uint32_t *find(uint32_t address)
{
	return address == BUS_CLOCK_ENABLE ? &clock_enable : &values[(address - 0x1D000000) / 4];
}

uint32_t hw_read(uint32_t address)
{
	if (address == MEMORY_COMMAND && busy_reads) {
		busy_reads--;
		return IS_BUSY;
	}
	return *find(address);
}

void hw_write(uint32_t address, uint32_t value)
{
	printf("%08x %08x%s\n", address, value, busy_reads ? " while busy" : "");
	*find(address) = value;
	if (address == MEMORY_COMMAND)
		busy_reads = BUSY_READS;
}

int main(void)
{
	/* The IPL clears bits 0 and 5 of the settings, and ignores the higher bits. */
	*find(MEMORY_SETTINGS) = 0xFF31;
	memory_start();
	return busy_reads;
}
