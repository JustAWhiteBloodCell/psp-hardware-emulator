#ifndef NAND_H
#define NAND_H

#include <stdbool.h>
#include <stdint.h>

#define NAND_PAGE_WORDS 128

void nand_reset(void);
// Returns false if the page has an error or is not an IPL page.
bool nand_read_ipl_page(uint32_t page, uint32_t words[NAND_PAGE_WORDS]);

#endif
