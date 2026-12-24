#include "nand.h"

void nand_reset(void) {}
bool nand_read_ipl_page(uint32_t page, uint32_t words[NAND_PAGE_WORDS]) {
    (void)page;
    (void)words;
    return false;
}
