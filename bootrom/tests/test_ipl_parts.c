#include "../src/errors.h"
#include "../src/hw.h"
#include "../src/ipl.h"
#include "check.h"
#include "fake_hw.h"

static void test_first_page(void) {
    uint32_t table[NAND_PAGE_WORDS] = {0};
    table[0] = 0x00050004; // Entry 0 is 4 and entry 1 is 5.
    table[127] = 0xFFFF0000;
    check_equal("page: block 0", ipl_first_page(table, 0), 128);
    check_equal("page: block 3 is in the same NAND block", ipl_first_page(table, 3), 152);
    check_equal("page: block 4 uses entry 1", ipl_first_page(table, 4), 160);
    check_equal("page: the last block", ipl_first_page(table, 1023), 0xFFFFu * 32 + 24);
}

static void test_find_table(void) {
    uint32_t table[NAND_PAGE_WORDS];

    fake_reset();
    fake_add_page(128)->read_error = true;
    fake_add_page(160)->id = 0;
    fake_add_page(161)->words[0] = 1;
    fake_add_page(192)->words[0] = 2;
    check_equal("table: found after two incorrect pages", ipl_find_table(table), 1);
    check_equal("table: contents", table[0], 2);
    check_equal("table: examined three pages", fake_page_reads(), 3);

    fake_reset();
    check_equal("table: an empty NAND has no table", ipl_find_table(table), 0);
    check_equal("table: stops before page 65536", fake_last_page(), 65504);
}

static uint32_t check_header(uint32_t load, uint32_t size, uint32_t previous, uint32_t checksum) {
    struct ipl_header header = {load, size, 0, previous};
    return ipl_check_header(&header, checksum);
}

static void test_header(void) {
    check_equal("header: correct", check_header(0x04000000, 0x100, 7, 7), BOOT_OK);
    check_equal("header: incorrect checksum", check_header(0x04000000, 0x100, 7, 8), 0xB0070006);
    check_equal("header: no size limit", check_header(0x04000000, 0xFFFFFFFF, 7, 7), BOOT_OK);
}

static uint32_t copy(uint32_t size) {
    fake_reset();
    fake_enable_graphics_memory();
    hw_write(0x1FD00010, 0xFFFFFFFF);
    hw_write(0x1FD00014, 3);
    hw_write(0x1FD00018, 0x100);
    return ipl_copy_data(0x04001000, size);
}

static void test_copy(void) {
    check_equal("copy: the checksum ignores overflow", copy(8), 2);
    check_equal("copy: two words", fake_store_count(), 2);
    check_equal("copy: first word", fake_loaded(0x04001000), 0xFFFFFFFF);
    check_equal("copy: second word", fake_loaded(0x04001004), 3);
    check_equal("copy: an odd size adds a full word", copy(9), 0x102);
    check_equal("copy: size zero copies one word", copy(0), 0xFFFFFFFF);
    check_equal("copy: only one word", fake_store_count(), 1);
    copy(0xFF0);
    check_equal("copy: the maximum size fills the block", fake_store_count(), 1020);

    fake_reset();
    fake_enable_graphics_memory();
    fake_set(0x1FD01000, 0x77);
    check_equal("copy: a larger size reads after the block", ipl_copy_data(0x04001000, 0xFF4), 0x77);
    check_equal("copy: a larger size copies all words", fake_store_count(), 1021);
}

void test_ipl_parts(void) {
    test_first_page();
    test_find_table();
    test_header();
    test_copy();
}
