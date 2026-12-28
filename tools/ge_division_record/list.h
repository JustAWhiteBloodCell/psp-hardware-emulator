/* Makes the list of commands for the GE. The numbers of the commands are in
 * docs/hardware/graphics-engine.md#commands. */
#ifndef LIST_H
#define LIST_H

#include <stdint.h>

#define SCREEN_OFFSET 0x4C /* X, and then Y */
#define Z_SCALE 0x44
#define Z_CENTER 0x47

struct vertex {
    float x, y, z;
};

/* The numbers of the GE have 16 bits. This removes the other bits. */
float shorten(float number);
uint32_t to_bits(float number);
float from_bits(uint32_t bits);

/* Starts a list with all settings. Clip W is the Z of the vertex. Clip Z is
 * slope * W + constant. */
void list_start(const struct vertex *vertices, float slope, float constant);
void put(uint32_t command, uint32_t argument);
void put_float(uint32_t command, float number);
/* The axis is 0 for X, 1 for Y and 2 for Z. */
void put_viewport(int axis, float scale, float center);
/* Changes one number of the projection matrix. */
void put_projection(uint32_t index, float number);
void put_points(uint32_t count);
void put_triangle(void);
/* Ends the list and draws it. */
int list_draw(void);
/* The same, but clears the two buffers first. */
int list_run(void);

#endif
