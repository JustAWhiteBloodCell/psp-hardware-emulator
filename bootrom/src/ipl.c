// See docs/hardware/boot-rom.md#6-ipl-blocks
#include "ipl.h"

#include "errors.h"
#include "hw.h"
#include "kirk.h"
#include "registers.h"
#include "stick.h"

#define FIRST_TABLE_PAGE 128
#define LAST_PAGE 65535
#define PAGES_PER_NAND_BLOCK 32
#define PAGES_PER_IPL_BLOCK 8
#define IPL_BLOCKS_PER_NAND_BLOCK 4
#define TABLE_ENTRIES 256
#define MAXIMUM_IPL_BLOCKS (TABLE_ENTRIES * IPL_BLOCKS_PER_NAND_BLOCK)
#define HEADER_SIZE 0x10
#define MAXIMUM_DATA_SIZE (0x1000 - HEADER_SIZE)

bool ipl_find_table(uint32_t table[NAND_PAGE_WORDS]) {
    for (uint32_t page = FIRST_TABLE_PAGE; page <= LAST_PAGE; page += PAGES_PER_NAND_BLOCK) {
        if (nand_read_ipl_page(page, table)) return true;
    }
    return false;
}

static uint32_t table_entry(const uint32_t table[NAND_PAGE_WORDS], uint32_t index) {
    return (table[index / 2] >> (index % 2 * 16)) & 0xFFFF;
}

uint32_t ipl_first_page(const uint32_t table[NAND_PAGE_WORDS], uint32_t block) {
    return table_entry(table, block / IPL_BLOCKS_PER_NAND_BLOCK) * PAGES_PER_NAND_BLOCK +
           block % IPL_BLOCKS_PER_NAND_BLOCK * PAGES_PER_IPL_BLOCK;
}

static bool read_block(uint32_t first_page) {
    uint32_t words[NAND_PAGE_WORDS];
    uint32_t destination = BLOCK_BUFFER;
    for (uint32_t page = first_page; page < first_page + PAGES_PER_IPL_BLOCK; page++) {
        if (!nand_read_ipl_page(page, words)) return false;
        for (uint32_t i = 0; i < NAND_PAGE_WORDS; i++, destination += 4) hw_write(destination, words[i]);
    }
    return true;
}

static struct ipl_header read_header(void) {
    return (struct ipl_header){
        .load_address = hw_read(BLOCK_BUFFER + 0x0),
        .data_size = hw_read(BLOCK_BUFFER + 0x4),
        .entry_point = hw_read(BLOCK_BUFFER + 0x8),
        .previous_checksum = hw_read(BLOCK_BUFFER + 0xC),
    };
}

uint32_t ipl_check_header(const struct ipl_header *header, uint32_t checksum) {
    if (header->previous_checksum != checksum) return ERROR_CHECKSUM;
    if (header->load_address && header->data_size > MAXIMUM_DATA_SIZE) return ERROR_DATA_SIZE;
    return BOOT_OK;
}

uint32_t ipl_copy_data(uint32_t load_address, uint32_t data_size) {
    uint32_t checksum = 0;
    uint32_t offset = 0;
    do {
        uint32_t word = hw_read(BLOCK_BUFFER + HEADER_SIZE + offset);
        hw_store(load_address + offset, word);
        checksum += word;
        offset += 4;
    } while (offset < data_size);
    return checksum;
}

static uint32_t open_block(uint32_t *checksum, uint32_t *entry_point) {
    if (!kirk_decrypt_block()) return ERROR_KIRK;
    struct ipl_header header = read_header();
    uint32_t error = ipl_check_header(&header, *checksum);
    if (error) return error;
    if (header.load_address) *checksum = ipl_copy_data(header.load_address, header.data_size);
    *entry_point = header.entry_point;
    return BOOT_OK;
}

// Returns BOOT_OK or an error code. Only the NAND has a table.
typedef uint32_t block_reader(const uint32_t *table, uint32_t block);

static uint32_t read_from_nand(const uint32_t *table, uint32_t block) {
    if (block == MAXIMUM_IPL_BLOCKS) return ERROR_NO_ENTRY_POINT;
    return read_block(ipl_first_page(table, block)) ? BOOT_OK : ERROR_IPL_PAGE;
}

static uint32_t read_from_stick(const uint32_t *no_table, uint32_t block) {
    (void)no_table;
    stick_read_block(block);
    return BOOT_OK;
}

static uint32_t run(block_reader *read, const uint32_t *table) {
    uint32_t checksum = 0;
    for (uint32_t block = 0;; block++) {
        uint32_t entry_point = 0;
        uint32_t error = read(table, block);
        if (!error) error = open_block(&checksum, &entry_point);
        if (error) return error;
        if (entry_point) checksum = hw_call_ipl(entry_point, checksum);
    }
}

uint32_t ipl_run_from_nand(void) {
    uint32_t table[NAND_PAGE_WORDS];
    if (!ipl_find_table(table)) return ERROR_NO_BLOCK_TABLE;
    return run(read_from_nand, table);
}

uint32_t ipl_run_from_stick(void) {
    return run(read_from_stick, 0);
}
