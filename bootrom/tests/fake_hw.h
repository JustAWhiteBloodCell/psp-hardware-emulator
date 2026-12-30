// Simulated registers. The addresses here are literal on purpose:
// a wrong value in src/registers.h must make a test fail.
#ifndef FAKE_HW_H
#define FAKE_HW_H

#include <stdbool.h>
#include <stdint.h>

#define FAKE_IPL_ID 0x6DC64A38u
#define FAKE_CIPHER 0x5A5A1234u // Invented. Not related to KIRK.
#define FAKE_GRAPHICS_MEMORY 0x04000000u

enum fake_kirk { KIRK_GOOD, KIRK_NEEDS_PHASE_2, KIRK_BAD_RESULT };

struct fake_page {
    uint32_t number;
    uint32_t words[128];
    uint32_t id;
    bool read_error;
};

extern enum fake_kirk fake_kirk_mode;

void fake_reset(void);
// Prints the reason and stops the tests.
void fake_die(const char *what, uint32_t address);
// Stops the tests if the code waits with no end.
void fake_count_read(uint32_t address);
void fake_set(uint32_t address, uint32_t value);
uint32_t fake_get(uint32_t address);
struct fake_page *fake_add_page(uint32_t number);
// Returns the word that the IPL copy put at this address, or 0.
uint32_t fake_loaded(uint32_t address);
unsigned fake_store_count(void);
unsigned fake_page_reads(void);
uint32_t fake_last_page(void);
// The position of the first write with this value, or -1.
int fake_write_index(uint32_t address, uint32_t value);
int fake_last_write_index(uint32_t address, uint32_t value);
unsigned fake_delay_before(int write_index);
unsigned fake_delay_total(void);
// The reads of the memory size, which are only a delay.
unsigned fake_size_reads_before(int write_index);
unsigned fake_ipl_calls(void);
uint32_t fake_last_entry_point(void);
uint32_t fake_last_checksum(void);
// The IPL returns with this value more in $s7.
void fake_change_checksum(uint32_t difference);
void fake_enable_graphics_memory(void);

#endif
