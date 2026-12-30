#include "fake_hw.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/hw.h"
#include "fake_stick.h"

#define MAX_REGISTERS 64
#define MAX_PAGES 96
#define MAX_WRITES 4096
#define MEMORY_WORDS (0x200000 / 4)
#define BUSY_READS 3
#define READ_LIMIT 50000000

struct cell { uint32_t address, value; };
struct write { uint32_t address, value; unsigned delay_before, size_reads_before; };

enum fake_kirk fake_kirk_mode;
static struct cell registers[MAX_REGISTERS];
static unsigned register_count;
static struct fake_page pages[MAX_PAGES];
static unsigned page_count;
static struct write writes[MAX_WRITES];
static unsigned write_count, store_count, page_reads, reads, delay_total;
static unsigned ipl_calls, size_reads;
static uint32_t last_page, last_entry_point, last_checksum, checksum_difference;
static uint32_t block_buffer[1024], page_buffer[128], spare_buffer[3];
static uint32_t memory[MEMORY_WORDS];
static int nand_busy, dma_busy, graphics_busy, kirk_busy;
static bool graphics_ready, kirk_synced;

void fake_die(const char *what, uint32_t address) {
    printf("FAIL simulated hardware: %s at 0x%08X\n", what, address);
    exit(1);
}

static uint32_t *cell(uint32_t address) {
    for (unsigned i = 0; i < register_count; i++)
        if (registers[i].address == address) return &registers[i].value;
    return NULL;
}

void fake_set(uint32_t address, uint32_t value) {
    uint32_t *found = cell(address);
    if (!found) {
        if (register_count == MAX_REGISTERS) fake_die("too many registers", address);
        registers[register_count].address = address;
        found = &registers[register_count++].value;
    }
    *found = value;
}

uint32_t fake_get(uint32_t address) {
    if (address >= 0x1FD00000 && address < 0x1FD01000) return block_buffer[(address - 0x1FD00000) / 4];
    uint32_t *found = cell(address);
    if (!found) fake_die("unknown register", address);
    return *found;
}

void fake_reset(void) {
    static const uint32_t known[] = {
        0x1C100000, 0x1C100040, 0x1C10004C, 0x1C100050, 0x1C100054, 0x1C100058, 0x1C100068, 0x1C100078, 0x1C10007C,
        0x1D101004, 0x1D101008, 0x1D101014, 0x1D101020, 0x1D101024, 0x1D101028,
        0x1D500010, 0x1D500040, 0x1DE0000C, 0x1DE00010, 0x1DE00014, 0x1DE0001C, 0x1DE00028,
        0x1DE0002C, 0x1DE00030, 0x1E240000, 0x1E240004, 0x1E240040, 0x00013FFC,
    };
    register_count = page_count = write_count = store_count = page_reads = reads = delay_total = 0;
    nand_busy = dma_busy = graphics_busy = kirk_busy = 0;
    graphics_ready = kirk_synced = false;
    fake_kirk_mode = KIRK_GOOD;
    last_page = last_entry_point = last_checksum = checksum_difference = 0;
    ipl_calls = size_reads = 0;
    memset(block_buffer, 0, sizeof block_buffer);
    memset(memory, 0, sizeof memory);
    for (unsigned i = 0; i < sizeof known / sizeof *known; i++) fake_set(known[i], 0);
    fake_set(0x1D101004, 1);
    fake_stick_reset();
}

struct fake_page *fake_add_page(uint32_t number) {
    if (page_count == MAX_PAGES) fake_die("too many pages", number);
    struct fake_page *page = &pages[page_count++];
    memset(page, 0, sizeof *page);
    page->number = number;
    page->id = FAKE_IPL_ID;
    return page;
}

static void finish_dma(void) {
    uint32_t number = fake_get(0x1D101020) >> 10;
    memset(page_buffer, 0xFF, sizeof page_buffer);
    memset(spare_buffer, 0xFF, sizeof spare_buffer);
    fake_set(0x1D101028, 0);
    for (unsigned i = 0; i < page_count; i++) {
        if (pages[i].number != number) continue;
        memcpy(page_buffer, pages[i].words, sizeof page_buffer);
        spare_buffer[1] = pages[i].id;
        fake_set(0x1D101028, pages[i].read_error);
    }
    fake_set(0x1D101024, fake_get(0x1D101024) & ~1u);
}

static void finish_kirk_phase_1(void) {
    if (fake_kirk_mode == KIRK_NEEDS_PHASE_2) {
        fake_set(0x1DE0001C, 0x10);
        return;
    }
    for (unsigned i = 0; i < 1024; i++) block_buffer[i] ^= FAKE_CIPHER;
    fake_set(0x1DE00014, fake_kirk_mode == KIRK_BAD_RESULT ? 5 : 0);
    fake_set(0x1DE0001C, 0x01);
}

static void finish_kirk(void) {
    if (fake_get(0x1DE0000C) == 1) finish_kirk_phase_1();
    else fake_set(0x1DE0001C, 0x02);
}

void fake_count_read(uint32_t address) {
    if (++reads > READ_LIMIT) fake_die("endless wait", address);
}

uint32_t hw_read(uint32_t address) {
    fake_count_read(address);
    if (address == 0x1C100040) size_reads++;
    if (address == 0x1D200034) return fake_stick_take_word();
    if (address >= 0x1FF00000 && address < 0x1FF00200) return page_buffer[(address - 0x1FF00000) / 4];
    if (address >= 0x1FF00900 && address < 0x1FF0090C) return spare_buffer[(address - 0x1FF00900) / 4];
    if (address == 0x1D101004 && nand_busy && --nand_busy == 0) fake_set(address, 1);
    if (address == 0x1D101024 && dma_busy && --dma_busy == 0) finish_dma();
    if (address == 0x1D500010 && graphics_busy && --graphics_busy == 0) fake_set(address, 0);
    if (address == 0x1DE0001C && kirk_busy && --kirk_busy == 0) finish_kirk();
    return fake_get(address);
}

static void start_dma(uint32_t control) {
    if (control != 0x301) fake_die("wrong DMA control", control);
    if (nand_busy) fake_die("DMA while the NAND is busy", 0x1D101024);
    last_page = fake_get(0x1D101020) >> 10;
    page_reads++;
    dma_busy = BUSY_READS;
}

static void start_kirk(uint32_t phase) {
    if (phase == 1) {
        if (!kirk_synced) fake_die("KIRK start without sync", 0x1DE0000C);
        if (fake_get(0x1DE00010) != 1) fake_die("wrong KIRK command", 0x1DE00010);
        if (fake_get(0x1DE0002C) != 0x1FD00000) fake_die("wrong KIRK source", 0x1DE0002C);
        if (fake_get(0x1DE00030) != 0x1FD00000) fake_die("wrong KIRK destination", 0x1DE00030);
    }
    fake_set(0x1DE0001C, 0);
    kirk_busy = BUSY_READS;
}

void hw_write(uint32_t address, uint32_t value) {
    kirk_synced = kirk_synced && address == 0x1DE0000C;
    if (address >= 0x1FD00000 && address < 0x1FD01000) {
        block_buffer[(address - 0x1FD00000) / 4] = value;
        return;
    }
    if (address == 0x1D200034) {
        fake_stick_put_word(value);
        return;
    }
    if (write_count < MAX_WRITES) writes[write_count++] = (struct write){address, value, delay_total, size_reads};
    fake_get(address); // Stops if the register is unknown.
    fake_set(address, value);
    if (address == 0x1D101008) { nand_busy = BUSY_READS; fake_set(0x1D101004, 0); }
    if (address == 0x1D101014 && nand_busy) fake_die("controller reset while the NAND is busy", address);
    if (address == 0x1D101024) start_dma(value);
    if (address == 0x1D500010) graphics_busy = BUSY_READS;
    if (address == 0x1D500040 && graphics_busy) fake_die("enable during the reset", address);
    if (address == 0x1D500040) graphics_ready = value == 1;
    if (address == 0x1DE0000C) start_kirk(value);
}

void hw_store(uint32_t address, uint32_t value) {
    uint32_t index = (address - FAKE_GRAPHICS_MEMORY) / 4;
    if (!graphics_ready) fake_die("graphics memory does not operate", address);
    if (address % 4 || index >= MEMORY_WORDS) fake_die("store out of range", address);
    memory[index] = value;
    store_count++;
}

void hw_delay(uint32_t loops) { delay_total += loops; }
void hw_sync(void) { kirk_synced = true; }

// The simulated IPL always returns, so each test ends with an error code.
uint32_t hw_call_ipl(uint32_t entry_point, uint32_t checksum) {
    last_entry_point = entry_point;
    last_checksum = checksum;
    ipl_calls++;
    return checksum + checksum_difference;
}

unsigned fake_ipl_calls(void) { return ipl_calls; }
uint32_t fake_last_entry_point(void) { return last_entry_point; }
uint32_t fake_last_checksum(void) { return last_checksum; }
void fake_change_checksum(uint32_t difference) { checksum_difference = difference; }
unsigned fake_delay_total(void) { return delay_total; }

uint32_t fake_loaded(uint32_t address) { return memory[(address - FAKE_GRAPHICS_MEMORY) / 4]; }
unsigned fake_store_count(void) { return store_count; }
unsigned fake_page_reads(void) { return page_reads; }
uint32_t fake_last_page(void) { return last_page; }
void fake_enable_graphics_memory(void) { graphics_ready = true; }

int fake_write_index(uint32_t address, uint32_t value) {
    for (unsigned i = 0; i < write_count; i++)
        if (writes[i].address == address && writes[i].value == value) return (int)i;
    return -1;
}

int fake_last_write_index(uint32_t address, uint32_t value) {
    int last = -1;
    for (unsigned i = 0; i < write_count; i++)
        if (writes[i].address == address && writes[i].value == value) last = (int)i;
    return last;
}

unsigned fake_delay_before(int index) { return index < 0 ? 0 : writes[index].delay_before; }
unsigned fake_size_reads_before(int index) { return index < 0 ? 0 : writes[index].size_reads_before; }
