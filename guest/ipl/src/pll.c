#include "pll.h"

#include <stdbool.h>

#include "hw.h"
#include "registers.h"
#include "text.h"

enum { CHANGE = 1 << 7, MOST_READS = 2000000 };

/* That the change is ready when the bit is 0 is a guess.
 * See docs/hardware/wake-up-1.50.md#what-we-do-not-know */
static bool wait_for_change(void)
{
	for (int i = 0; i < MOST_READS; i++)
		if (!(hw_read(PLL_INDEX) & CHANGE))
			return true;
	return false;
}

void pll_set(uint32_t index)
{
	bool is_ready;

	hw_write(PLL_INDEX, CHANGE | index);
	is_ready = wait_for_change();
	text_write("PLL index: ");
	text_write_hex(index);
	text_write(is_ready ? "\n" : ", ERROR, the change did not end\n");
}
