/* What record.c needs from the console. The tests have their own version. */
#ifndef GE_H
#define GE_H

#include <stdint.h>

#define SIDE 512 /* the width and the height of the two buffers, in pixels of 16 bits */
/* The addresses of the two buffers for the GE. The picture of the console is at the start of the
 * graphics memory. */
#define COLORS 0x04100000
#define DEPTHS 0x04180000

/* Draws a list. Returns 0 if the GE does not finish it in time. */
int ge_run(const uint32_t *list, uint32_t count);
/* Writes 0 to all pixels of the two buffers. */
void ge_clear(void);
volatile uint16_t *ge_colors(void);
volatile uint16_t *ge_depths(void);
/* The address that a list uses. */
uint32_t ge_address(const volatile void *data);
/* The CPU reads and writes 32 bits of the graphics memory, without its cache. */
uint32_t ge_read(uint32_t address);
void ge_write(uint32_t address, uint32_t value);
/* Sets the width of the address translation. Returns the old width, or a negative error. */
int ge_set_width(uint32_t width);
/* Microseconds. */
uint32_t ge_time(void);
/* Returns 0 if the computer refuses the data. */
int write_file(const void *data, uint32_t size);

#endif
