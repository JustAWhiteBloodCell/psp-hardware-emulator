#include "ipl.h"

bool ipl_find_table(uint32_t table[NAND_PAGE_WORDS]) { return table == 0; }
uint32_t ipl_first_page(const uint32_t table[NAND_PAGE_WORDS], uint32_t block) { return table[0] * 0 + block * 0; }
uint32_t ipl_check_header(const struct ipl_header *header, uint32_t checksum) { return header->load_address * 0 + checksum * 0; }
uint32_t ipl_copy_data(uint32_t load_address, uint32_t data_size) { return load_address * 0 + data_size * 0; }
uint32_t ipl_run(void) { return 0; }
