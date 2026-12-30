#ifndef IPL_H
#define IPL_H

#include <stdbool.h>
#include <stdint.h>

#include "nand.h"

struct ipl_header {
    uint32_t load_address;
    uint32_t data_size;
    uint32_t entry_point;
    uint32_t previous_checksum;
};

bool ipl_find_table(uint32_t table[NAND_PAGE_WORDS]);
uint32_t ipl_first_page(const uint32_t table[NAND_PAGE_WORDS], uint32_t block);
// Returns BOOT_OK or an error code.
uint32_t ipl_check_header(const struct ipl_header *header, uint32_t checksum);
// They load and call the IPL. They return only with an error code.
uint32_t ipl_run_from_nand(void);
uint32_t ipl_run_from_stick(void);
// Copies the data from the block buffer. Returns the checksum of the data.
uint32_t ipl_copy_data(uint32_t load_address, uint32_t data_size);

#endif
