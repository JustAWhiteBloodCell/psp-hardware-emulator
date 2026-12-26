/* The chip for the power and the buttons. See docs/hardware/syscon.md */
#ifndef SYSCON_H
#define SYSCON_H

#include <stdbool.h>
#include <stdint.h>

enum syscon_command { SYSCON_VERSION = 0x01, SYSCON_START_REASON = 0x0E };

void syscon_start(void);
/* Sends a command with no data. Gives false if there is no correct answer. */
bool syscon_read(enum syscon_command command, uint8_t *data, uint32_t size);

#endif
