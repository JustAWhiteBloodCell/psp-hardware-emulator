/* Starts pll.c on the host with an invented register. The argument is the number of reads
 * before the change is ready. A negative number tells that it is never ready. */
#include <stdio.h>
#include <stdlib.h>

#include "../src/hw.h"
#include "../src/pll.h"
#include "../src/registers.h"
#include "../src/text.h"

static int reads_before_ready;
static uint32_t value;

void hw_write(uint32_t address, uint32_t new_value)
{
	if (address == PLL_INDEX)
		value = new_value;
}

uint32_t hw_read(uint32_t address)
{
	if (address != PLL_INDEX)
		return 0;
	if (reads_before_ready >= 0 && reads_before_ready-- == 0)
		value &= 0x0F;
	return value;
}

void text_write(const char *text)
{
	fputs(text, stdout);
}

void text_write_hex(uint32_t number)
{
	printf("%08x", number);
}

int main(int count, char **arguments)
{
	reads_before_ready = count > 1 ? atoi(arguments[1]) : 0;
	pll_set(3);
	return 0;
}
