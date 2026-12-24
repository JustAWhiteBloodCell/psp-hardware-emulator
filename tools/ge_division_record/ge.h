/* What record.c needs from the console. The tests have their own version. */
#ifndef GE_H
#define GE_H

#include <stdint.h>

#define SIDE 512 /* the width and the height of the two buffers, in pixels of 16 bits */

/* Draws a list. Returns 0 if the GE does not finish it in time. */
int ge_run(const uint32_t *list, uint32_t count);
/* Writes 0 to all pixels of the two buffers. */
void ge_clear(void);
volatile uint16_t *ge_colors(void);
volatile uint16_t *ge_depths(void);
/* The address that a list uses. */
uint32_t ge_address(const volatile void *data);
/* Returns 0 if the computer refuses the data. */
int write_file(const void *data, uint32_t size);

#endif
