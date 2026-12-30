// Simulated Memory Stick and its controller. See docs/hardware/memory-stick.md
#ifndef FAKE_STICK_H
#define FAKE_STICK_H

#include <stdint.h>

#include "fake_ipl.h"

enum fake_stick_error { STICK_NO_ANSWER, STICK_REFUSES, STICK_CRC_ERROR };

void fake_stick_reset(void);
// The next `count` sector commands fail in this way.
void fake_stick_fail(enum fake_stick_error error, unsigned count);
// The stick starts only after this number of GET_INT packets.
void fake_stick_set_start(unsigned packets);
void fake_stick_add_block(uint32_t number, struct fake_block block);
// The number of packets with this code.
unsigned fake_stick_packets(uint32_t code);
// The sectors that the ROM asked for.
unsigned fake_stick_commands(void);
uint32_t fake_stick_sector(unsigned command);
// The words that select the registers.
uint32_t fake_stick_windows(void);

// Only for fake_hw.c. They are the two directions of the FIFO.
uint32_t fake_stick_take_word(void);
void fake_stick_put_word(uint32_t value);

#endif
