/* Our own IPL. See docs/own-ipl.md */
#include "memory.h"
#include "text.h"

#include <stdbool.h>
#include <stdint.h>

#define MAIN_MEMORY 0xA8000000
enum { MAIN_SIZE = 32 << 20, MEMORY_STEP = 64 << 10 };

static bool memory_operates(void)
{
	for (uint32_t at = 0; at < MAIN_SIZE; at += MEMORY_STEP)
		*(volatile uint32_t *)(MAIN_MEMORY + at) = ~at;
	for (uint32_t at = 0; at < MAIN_SIZE; at += MEMORY_STEP)
		if (*(volatile uint32_t *)(MAIN_MEMORY + at) != ~at)
			return false;
	return true;
}

static void write_result(const char *name, bool is_correct)
{
	text_write(name);
	text_write(is_correct ? ": ok\n" : ": ERROR\n");
}

void ipl_main(void)
{
	text_start();
	text_write("own IPL\n");
	memory_start();
	if (!memory_operates()) {
		write_result("main memory", false);
		return;
	}
	write_result("main memory", true);
	text_write("end\n");
}
