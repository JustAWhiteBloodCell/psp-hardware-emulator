#include "../src/stick.h"

#include "../src/ipl.h"
#include "check.h"
#include "fake_stick.h"

static void prepare(void) {
    fake_reset();
    fake_enable_graphics_memory();
}

static void test_start(void) {
    prepare();
    fake_set(0x1C100054, 0x1);
    fake_set(0x1C100050, 0x608E);
    fake_set(0x1C10004C, 0xFFFFFFFF);
    stick_start();
    check_equal("stick: device clock keeps other bits", fake_get(0x1C100054), 0x101);
    check_equal("stick: bus clock keeps other bits", fake_get(0x1C100050), 0x648E);
    check_equal("stick: reset clears only the stick", fake_get(0x1C10004C), 0xFFFFFEFF);
    check_equal("stick: the pins are on", fake_get(0x1C100078), 0x10);
    check_equal("stick: selects the registers", fake_stick_windows(), 0x06100800);
    check_equal("stick: reads the registers one time", fake_stick_packets(4), 1);

    int bus_on = fake_write_index(0x1C100050, 0x648E);
    int bus_off = fake_write_index(0x1C100050, 0x608E);
    int device_off = fake_write_index(0x1C100054, 0x1);
    int no_reset = fake_write_index(0x1C10004C, 0xFFFFFEFF);
    check_equal("stick: the clocks stop before the end of the reset",
                bus_on < bus_off && bus_off < device_off && device_off < no_reset, 1);
}

static void test_slow_start(void) {
    prepare();
    fake_stick_set_start(5);
    stick_start();
    check_equal("stick: waits until the stick is ready", fake_stick_packets(7), 6);
    check_equal("stick: a slow start is no error", fake_write_index(0x00013FFC, 0xB0070002), -1);
}

static void test_ipl(void) {
    prepare();
    fake_stick_add_block(0, (struct fake_block){0x04000000, 0xFF0, 0, 0, 0});
    fake_stick_add_block(1, (struct fake_block){0x04002000, 4, 0x04002000, 28 * 128, 0x40});
    stick_start();
    check_equal("stick: block 2 has an incorrect checksum", ipl_run_from_stick(), 0xB0070006);
    check_equal("stick: starts the IPL", fake_last_entry_point(), 0x04002000);
    check_equal("stick: data from the last sector", fake_loaded(0x040011EC - 0x210), 7);
    check_equal("stick: data of the second block", fake_loaded(0x04002000), 0x40);
    check_equal("stick: the first sector", fake_stick_sector(0), 16);
    check_equal("stick: the first sector of block 1", fake_stick_sector(8), 24);
    check_equal("stick: one command for each sector", fake_stick_commands(), 24);
    check_equal("stick: no NAND read", fake_page_reads(), 0);
}

static void test_error(const char *what, enum fake_stick_error error) {
    prepare();
    fake_stick_add_block(0, (struct fake_block){0x04000000, 4, 0x04000000, 0, 0x55});
    stick_start();
    fake_stick_fail(error, 3);
    ipl_run_from_stick();
    check_equal(what, fake_loaded(0x04000000), 0x55);
    check_equal("stick: reads the same sector again", fake_stick_sector(3), 16);
    check_equal("stick: then reads the next sector", fake_stick_sector(4), 17);
    check_equal("stick: shows the error", fake_write_index(0x00013FFC, 0xB0070002) >= 0, 1);
    check_equal("stick: removes the error after a good read", fake_get(0x00013FFC), 0);
}

void test_stick(void) {
    test_start();
    test_slow_start();
    test_ipl();
    test_error("stick: no answer", STICK_NO_ANSWER);
    test_error("stick: a refused command", STICK_REFUSES);
    test_error("stick: a CRC error", STICK_CRC_ERROR);
}
