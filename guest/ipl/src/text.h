/* Text on the debug port. See docs/hardware/uart.md */
#ifndef TEXT_H
#define TEXT_H

#include <stdint.h>

void text_start(void);
/* The kernel also calls this function. */
void text_put(int character);
void text_write(const char *text);
void text_write_hex(uint32_t value);

#endif
