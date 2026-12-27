/* What the measurement needs from the console. The tests have their own version. */
#ifndef GE_H
#define GE_H

#include <stdint.h>

/* The areas in the graphics memory. The picture of the console is before them. */
#define COLORS 0x88000
#define DEPTHS 0x110000
#define TEXTURES 0x154000 /* TEXTURE_BYTES */
#define COPIES 0x1B4000   /* COPY_BYTES */
#define VERTICES 0x1D4000 /* VERTEX_BYTES */
#define TEXTURE_BYTES 0x60000
#define COPY_BYTES 0x20000
#define VERTEX_BYTES 0x20000

/* Microseconds from the start of the list. */
struct list_time {
    uint32_t finish; /* the interrupt of the finish command */
    uint32_t done;   /* the firmware tells that the list is done */
};

/* The graphics memory for the CPU, without its cache. */
uint8_t *graphics_memory(void);
/* The address that a list uses. */
uint32_t ge_address(const void *data);
/* Runs the list up to `end`. If `stall` is not 0, the GE first waits there. Then the program moves
 * this address by `step` commands at a time. Returns 0 if the GE does not finish in time, or if the
 * time of the program is over. */
int ge_run(const uint32_t *list, const uint32_t *end, const uint32_t *stall, uint32_t step,
           struct list_time *time);
/* Selects if the LCD shows a picture. */
int show_picture(int is_on);
/* Megahertz. */
int set_clock(uint32_t cpu, uint32_t bus);
void read_clock(uint32_t *cpu, uint32_t *bus);

#endif
