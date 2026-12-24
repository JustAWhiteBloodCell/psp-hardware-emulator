#include "../src/kirk.h"

#include "../src/hw.h"
#include "check.h"
#include "fake_hw.h"

void test_kirk(void) {
    fake_reset();
    hw_write(0x1FD00000, 0x12345678 ^ FAKE_CIPHER);
    check_equal("kirk: decrypts a block", kirk_decrypt_block(), 1);
    check_equal("kirk: the result is in the buffer", fake_get(0x1FD00000), 0x12345678);
    check_equal("kirk: completes phase 1", fake_get(0x1DE00028), 0x01);

    fake_reset();
    fake_kirk_mode = KIRK_BAD_RESULT;
    check_equal("kirk: a result that is not zero is an error", kirk_decrypt_block(), 0);

    fake_reset();
    fake_kirk_mode = KIRK_NEEDS_PHASE_2;
    check_equal("kirk: phase 2 is an error", kirk_decrypt_block(), 0);
    int phase_1_end = fake_write_index(0x1DE00028, 0x10);
    int phase_2 = fake_write_index(0x1DE0000C, 2);
    int phase_2_end = fake_write_index(0x1DE00028, 0x02);
    check_equal("kirk: completes phase 1 before phase 2", phase_1_end >= 0 && phase_1_end < phase_2, 1);
    check_equal("kirk: completes phase 2", phase_2_end > phase_2, 1);
}
