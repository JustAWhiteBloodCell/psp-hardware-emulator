#include "../src/ipl.h"

#include "check.h"
#include "fake_ipl.h"

static void prepare(void) {
    fake_reset();
    fake_enable_graphics_memory();
}

static void test_good_ipl(void) {
    prepare();
    struct fake_page *table = fake_add_table();
    table->words[0] = 0x00090008; // Block 4 is in a different NAND block.
    fake_add_block(256, (struct fake_block){0x04000000, 4, 0, 0, 0x10});
    fake_add_block(264, (struct fake_block){0, 0, 0, 0x10, 0x999});
    fake_add_block(272, (struct fake_block){0x04000100, 4, 0, 0x10, 0x20});
    fake_add_block(280, (struct fake_block){0x04000200, 0xFF0, 0, 0x20, 0});
    // Pages 1 to 7 contain their number. Each has 128 words, and page 0 has zeros.
    fake_add_block(288, (struct fake_block){0x04002000, 4, 0x040F0000, 28 * 128, 0x40});
    check_equal("load: the block after the IPL is absent", ipl_run_from_nand(), 0xB0070004);
    check_equal("load: calls the IPL one time", fake_ipl_calls(), 1);
    check_equal("load: entry point", fake_last_entry_point(), 0x040F0000);
    check_equal("load: first block", fake_loaded(0x04000000), 0x10);
    check_equal("load: third block", fake_loaded(0x04000100), 0x20);
    check_equal("load: data from the last page", fake_loaded(0x040011EC), 7);
    check_equal("load: fifth block", fake_loaded(0x04002000), 0x40);
}

static void test_ipl_returns(void) {
    prepare();
    fake_add_table();
    fake_add_block(256, (struct fake_block){0x04000000, 4, 0x04000000, 0, 0x10});
    fake_add_block(264, (struct fake_block){0x04000100, 4, 0x04000100, 0x10, 0x20});
    ipl_run_from_nand();
    check_equal("load: continues after the IPL returns", fake_ipl_calls(), 2);
    check_equal("load: entry point of the next block", fake_last_entry_point(), 0x04000100);
    check_equal("load: data of the next block", fake_loaded(0x04000100), 0x20);
    check_equal("load: the IPL gets the checksum of its last block", fake_last_checksum(), 0x20);

    prepare();
    fake_add_table();
    fake_change_checksum(1);
    fake_add_block(256, (struct fake_block){0x04000000, 4, 0x04000000, 0, 0x10});
    fake_add_block(264, (struct fake_block){0x04000100, 4, 0x04000100, 0x11, 0x20});
    ipl_run_from_nand();
    check_equal("load: uses the checksum that the IPL returns", fake_ipl_calls(), 2);
}

static void test_bad_pages(void) {
    prepare();
    check_equal("load: no table", ipl_run_from_nand(), 0xB0070003);

    prepare();
    fake_add_table();
    fake_add_block(256, (struct fake_block){0, 0, 1, 0, 0})[7].id = 0;
    check_equal("load: page 7 has an incorrect ID", ipl_run_from_nand(), 0xB0070004);

    prepare();
    fake_add_table();
    fake_add_block(256, (struct fake_block){0, 0, 1, 0, 0})[3].read_error = true;
    check_equal("load: page 3 has a read error", ipl_run_from_nand(), 0xB0070004);
}

static void test_bad_blocks(void) {
    prepare();
    fake_add_table();
    fake_add_block(256, (struct fake_block){0, 0, 1, 0, 0});
    fake_kirk_mode = KIRK_BAD_RESULT;
    check_equal("load: KIRK error", ipl_run_from_nand(), 0xB0070005);

    prepare();
    fake_add_table();
    fake_add_block(256, (struct fake_block){0x04000000, 4, 1, 1, 0});
    check_equal("load: the first checksum must be zero", ipl_run_from_nand(), 0xB0070006);
    check_equal("load: an incorrect block does not start", fake_ipl_calls(), 0);
    check_equal("load: an incorrect block is not copied", fake_store_count(), 0);

    prepare();
    fake_add_table();
    fake_set(0x1FD01000, 0x77);
    fake_add_block(256, (struct fake_block){0x04000000, 0xFF4, 1, 0, 0});
    ipl_run_from_nand();
    check_equal("load: a size after the end of the block is no error", fake_ipl_calls(), 1);
    check_equal("load: the word after the block", fake_loaded(0x04000FF0), 0x77);
}

static void test_no_entry_point(void) {
    prepare();
    fake_add_table();
    for (uint32_t page = 256; page < 288; page += 8) fake_add_block(page, (struct fake_block){0});
    check_equal("load: stops at the end of the table", ipl_run_from_nand(), 0xB0070008);
    check_equal("load: reads all 1024 blocks", fake_page_reads(), 1 + 1024 * 8);
}

void test_ipl_load(void) {
    test_good_ipl();
    test_ipl_returns();
    test_bad_pages();
    test_bad_blocks();
    test_no_entry_point();
}
