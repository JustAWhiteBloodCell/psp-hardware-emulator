// See docs/hardware/boot-rom.md#4-nand-page-read
#include "nand.h"

#include "hw.h"
#include "registers.h"

#define NAND_READY 1u
#define NAND_RESET_COMMAND 0xFF
#define DMA_BUSY 1u
#define DMA_START 0x001
#define DMA_PAGE_DATA 0x100
#define DMA_SPARE_DATA 0x200
#define PAGE_NUMBER_SHIFT 10
#define IPL_PAGE_ID_ADDRESS (NAND_SPARE_BUFFER + 4)
#define IPL_PAGE_ID 0x6DC64A38

static void wait_until_ready(void) {
    while (!(hw_read(NAND_STATUS) & NAND_READY)) {}
}

void nand_reset(void) {
    hw_write(NAND_COMMAND, NAND_RESET_COMMAND);
    wait_until_ready();
    hw_write(NAND_CONTROLLER_RESET, 1);
}

static bool transfer_page(uint32_t page) {
    wait_until_ready();
    hw_write(NAND_DMA_ADDRESS, page << PAGE_NUMBER_SHIFT);
    hw_write(NAND_DMA_CONTROL, DMA_START | DMA_PAGE_DATA | DMA_SPARE_DATA);
    while (hw_read(NAND_DMA_CONTROL) & DMA_BUSY) {}
    return hw_read(NAND_DMA_STATUS) == 0;
}

bool nand_read_ipl_page(uint32_t page, uint32_t words[NAND_PAGE_WORDS]) {
    if (!transfer_page(page)) return false;
    if (hw_read(IPL_PAGE_ID_ADDRESS) != IPL_PAGE_ID) return false;
    for (uint32_t i = 0; i < NAND_PAGE_WORDS; i++) words[i] = hw_read(NAND_PAGE_BUFFER + i * 4);
    return true;
}
