// Makes an invented IPL in the simulated NAND. The table is at page 128.
#ifndef FAKE_IPL_H
#define FAKE_IPL_H

#include <stdint.h>

#include "fake_hw.h"

struct fake_block { uint32_t load, size, entry, previous, first_word; };

// Returns the table page. Each entry selects NAND block 8.
struct fake_page *fake_add_table(void);
// Returns the first of the 8 pages.
struct fake_page *fake_add_block(uint32_t first_page, struct fake_block block);

#endif
