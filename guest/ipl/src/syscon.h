/* The chip for the power and the buttons. See docs/hardware/syscon.md */
#ifndef SYSCON_H
#define SYSCON_H

#include <stdbool.h>
#include <stdint.h>

enum syscon_command {
	SYSCON_VERSION = 0x01, SYSCON_BUTTONS = 0x07, SYSCON_CLOCK = 0x09, SYSCON_SUPPLY = 0x0B,
	SYSCON_START_REASON = 0x0E, SYSCON_START_REQUEST = 0x0F, SYSCON_WRITE_SCRATCHPAD = 0x23,
	SYSCON_READ_SCRATCHPAD = 0x24, SYSCON_SLEEP = 0x36, SYSCON_LEDS = 0x47,
	SYSCON_STICK_POWER = 0x4C, SYSCON_CAPACITY = 0x61, SYSCON_FULL_CAPACITY = 0x67,
};
/* The parts of the scratchpad for a sleep: 4 bytes from byte 12, and 8 bytes from byte 16. */
enum { SYSCON_HIDDEN_ADDRESS = 12 << 2 | 2, SYSCON_SEED = 16 << 2 | 3 };

void syscon_start(void);
/* Sends a command with no data. Gives false if there is no correct answer. */
bool syscon_read(enum syscon_command command, uint8_t *data, uint32_t size);
/* The same with data for the command, a maximum of 9 bytes. */
bool syscon_ask(enum syscon_command command, const uint8_t *argument, uint32_t argument_size,
                uint8_t *data, uint32_t size);
/* The status byte of the last correct answer. */
uint8_t syscon_status(void);

#endif
