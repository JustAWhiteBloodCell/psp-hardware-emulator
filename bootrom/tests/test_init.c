#include "../src/init.h"

#include "check.h"
#include "fake_hw.h"

static void test_register_values(void) {
    fake_reset();
    fake_set(0x1C100058, 0x00000001);
    fake_set(0x1C100050, 0x00010000);
    fake_set(0x1C10004C, 0xFFFFFFFF);
    fake_set(0x1C100078, 0x00000100);
    fake_set(0x1E240000, 0xFFFFFFFF);
    fake_set(0x1E240040, 0x00000001);
    init_hardware();
    check_equal("init: device clock keeps other bits", fake_get(0x1C100058), 0x00800001);
    check_equal("init: bus clock keeps other bits", fake_get(0x1C100050), 0x0001608E);
    check_equal("init: reset clears only graphics and KIRK", fake_get(0x1C10004C), 0xFFFFFBF7);
    check_equal("init: I/O enable keeps other bits", fake_get(0x1C100078), 0x00000102);
    check_equal("init: GPIO 4 is not an output", fake_get(0x1E240000), 0xFFFFFFEF);
    check_equal("init: GPIO 4 is an input", fake_get(0x1E240040), 0x00000011);
    check_equal("init: graphics memory is enabled", fake_get(0x1D500040), 1);
}

static void test_sequence(void) {
    fake_reset();
    init_hardware();
    int steps[] = {
        fake_write_index(0x1C100058, 0x00800000), fake_write_index(0x1C100050, 0x0000608E),
        fake_write_index(0x1C100050, 0x00006000), fake_write_index(0x1C10004C, 0),
        fake_last_write_index(0x1C100050, 0x0000608E), fake_write_index(0x1C100078, 2),
        fake_write_index(0x1E240000, 0),          fake_write_index(0x1E240040, 0x10),
        fake_write_index(0x1D500010, 1),          fake_write_index(0x1D500040, 1),
    };
    int in_sequence = 1;
    for (int i = 0; i < 10; i++) in_sequence &= steps[i] == i;
    check_equal("init: the steps are in sequence", in_sequence, 1);
    check_equal("init: waits before the graphics memory reset", fake_delay_before(steps[8]), 100);
    check_equal("init: no read of the memory size before GPIO", fake_size_reads_before(steps[7]), 0);
    check_equal("init: 2048 reads before the graphics memory reset", fake_size_reads_before(steps[8]), 2048);
}

static void test_boot_source(void) {
    fake_reset();
    check_equal("source: pin 4 low selects the NAND", init_selects_memory_stick(), 0);
    check_equal("source: waits before it reads the pin", fake_delay_total(), 1000);
    check_equal("source: no frequency sets GPIO pin 4", fake_get(0x1C10007C), 0x10);
    check_equal("source: no frequency keeps the audio clock off", fake_get(0x1C100078), 0);

    fake_reset();
    fake_set(0x1C100068, 0x0000FFFF);
    init_selects_memory_stick();
    check_equal("source: ignores the lower frequency bits", fake_get(0x1C10007C), 0x10);

    fake_reset();
    fake_set(0x1C100068, 0x00010000);
    fake_set(0x1E240004, 0x10);
    check_equal("source: pin 4 high selects the Memory Stick", init_selects_memory_stick(), 1);
    check_equal("source: a frequency sets the audio clock", fake_get(0x1C100078), 0x800);
    check_equal("source: a frequency keeps GPIO pin 4 off", fake_get(0x1C10007C), 0);

    fake_reset();
    fake_set(0x1E240004, 0xFFFFFFEF);
    check_equal("source: ignores the other pins", init_selects_memory_stick(), 0);
}

void test_init(void) {
    test_register_values();
    test_sequence();
    test_boot_source();
}
