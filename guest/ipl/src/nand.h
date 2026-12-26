/* Reads pages of the NAND. See docs/hardware/nand.md#read-with-dma */
#ifndef NAND_H
#define NAND_H

#include <stdbool.h>
#include <stdint.h>

enum { PAGE_SIZE = 512, PAGE_WORDS = PAGE_SIZE / 4, SPARE_WORDS = 3 };

struct nand_page {
	uint32_t data[PAGE_WORDS];
	/* Bytes 4 to 15 of the spare data. */
	uint32_t spare[SPARE_WORDS];
};

void nand_start(void);
bool nand_read(uint32_t number, struct nand_page *page);

#endif
