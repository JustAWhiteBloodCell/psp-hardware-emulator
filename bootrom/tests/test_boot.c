#include "../src/boot.h"

#include "check.h"
#include "fake_ipl.h"
#include "fake_stick.h"

void test_boot(void) {
    fake_reset();
    fake_add_table();
    fake_add_block(256, (struct fake_block){0x04000000, 4, 0x04000000, 0, 0x77});
    boot();
    check_equal("boot: from power-on to the IPL", fake_ipl_calls(), 1);
    check_equal("boot: entry point", fake_last_entry_point(), 0x04000000);
    check_equal("boot: data in graphics memory", fake_loaded(0x04000000), 0x77);
    check_equal("boot: resets the NAND", fake_get(0x1D101008), 0xFF);

    fake_reset();
    fake_set(0x1E240004, 0x10);
    fake_stick_add_block(0, (struct fake_block){0x04000000, 4, 0x04000000, 0, 0x88});
    boot();
    check_equal("boot: pin 4 starts the IPL of the Memory Stick", fake_ipl_calls(), 1);
    check_equal("boot: data from the Memory Stick", fake_loaded(0x04000000), 0x88);
    check_equal("boot: no NAND read for the Memory Stick", fake_page_reads(), 0);
}
