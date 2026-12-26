#include "nand.h"

#include "hw.h"
#include "registers.h"

enum { NAND_CLOCK = 1 << 13, NAND_IO = 1 << 1, RESET_CHIP = 0xFF, READ_SPARE = 0x50, IS_READY = 1 };
enum { READ_PAGE = 0x301, IS_MOVING = 1, EXAMINE_ECC = 1 << 16, NUMBER_SHIFT = 10 };
#define TIMES 0x0B040205

static void wait_until_ready(void)
{
	while (!(hw_read(NAND_STATUS) & IS_READY)) {
	}
}

void nand_start(void)
{
	hw_set(BUS_CLOCK_ENABLE, NAND_CLOCK);
	hw_set(IO_ENABLE, NAND_IO);
	hw_write(NAND_TIMES, TIMES);
	hw_write(NAND_COMMAND, RESET_CHIP);
	wait_until_ready();
	hw_write(NAND_CONTROLLER_RESET, 1);
	hw_set(NAND_CONTROL, EXAMINE_ECC);
}

bool nand_read(uint32_t number, struct nand_page *page)
{
	wait_until_ready();
	hw_write(NAND_DMA_ADDRESS, number << NUMBER_SHIFT);
	hw_write(NAND_DMA_CONTROL, READ_PAGE);
	while (hw_read(NAND_DMA_CONTROL) & IS_MOVING) {
	}
	if (hw_read(NAND_DMA_STATUS))
		return false;
	for (int i = 0; i < PAGE_WORDS; i++)
		page->data[i] = hw_read(NAND_PAGE_BUFFER + i * 4);
	for (int i = 0; i < SPARE_WORDS; i++)
		page->spare[i] = hw_read(NAND_SPARE_BUFFER + i * 4);
	return true;
}

void nand_read_spare(uint32_t number, uint32_t *spare)
{
	wait_until_ready();
	hw_write(NAND_COMMAND, READ_SPARE);
	hw_write(NAND_ADDRESS, number << NUMBER_SHIFT);
	/* The first word has the ECC of the page. */
	hw_read(NAND_SERIAL_DATA);
	for (int i = 0; i < SPARE_WORDS; i++)
		spare[i] = hw_read(NAND_SERIAL_DATA);
	hw_write(NAND_CONTROLLER_RESET, 1);
}
