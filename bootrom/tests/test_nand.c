#include "../src/nand.h"

#include "check.h"
#include "fake_hw.h"

void test_nand(void) {
    uint32_t words[NAND_PAGE_WORDS];

    fake_reset();
    nand_reset();
    check_equal("nand: sends the reset command", fake_get(0x1D101008), 0xFF);
    check_equal("nand: resets the controller", fake_get(0x1D101014), 1);

    fake_reset();
    struct fake_page *page = fake_add_page(300);
    page->words[0] = 0x11223344;
    page->words[127] = 0x55667788;
    check_equal("nand: reads an IPL page", nand_read_ipl_page(300, words), 1);
    check_equal("nand: page address", fake_get(0x1D101020), 300u << 10);
    check_equal("nand: first word", words[0], 0x11223344);
    check_equal("nand: last word", words[127], 0x55667788);

    page->id = 0x6DC64A39;
    check_equal("nand: refuses an incorrect ID", nand_read_ipl_page(300, words), 0);
    page->id = FAKE_IPL_ID;
    page->read_error = true;
    check_equal("nand: refuses a read error", nand_read_ipl_page(300, words), 0);
}
