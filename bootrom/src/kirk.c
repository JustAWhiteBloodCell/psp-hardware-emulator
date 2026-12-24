// See docs/hardware/boot-rom.md#7-kirk
#include "kirk.h"

#include "hw.h"
#include "registers.h"

#define COMMAND_DECRYPT_IPL 1
#define START_PHASE_1 1
#define START_PHASE_2 2
#define PHASE_1_COMPLETE 0x01u
#define PHASE_2_COMPLETE 0x02u
#define PHASE_2_NECESSARY 0x10u

static uint32_t complete_phase(uint32_t status_bits) {
    uint32_t status;
    do {
        status = hw_read(KIRK_STATUS) & status_bits;
    } while (!status);
    hw_write(KIRK_COMMAND_END, status);
    return status;
}

bool kirk_decrypt_block(void) {
    hw_write(KIRK_COMMAND, COMMAND_DECRYPT_IPL);
    hw_write(KIRK_SOURCE, BLOCK_BUFFER);
    hw_write(KIRK_DESTINATION, BLOCK_BUFFER);
    hw_sync(); // See docs/hardware/boot-rom.md#changes-that-we-make
    hw_write(KIRK_START, START_PHASE_1);
    if (complete_phase(PHASE_1_COMPLETE | PHASE_2_NECESSARY) & PHASE_2_NECESSARY) {
        hw_write(KIRK_START, START_PHASE_2);
        complete_phase(PHASE_2_COMPLETE);
        return false;
    }
    return hw_read(KIRK_RESULT) == 0;
}
