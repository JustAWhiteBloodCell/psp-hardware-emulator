/* Makes display lists and reads their pixels. The buffer has SIZE x SIZE pixels. */
#ifndef DRAW_H
#define DRAW_H

#include <psptypes.h>
#include "commands.h"

enum { SIZE = 64, OLD_DEPTH = 200, NEW_DEPTH = 100 };

/* The two words before the position are the texel and the color. */
struct vertex {
	s16 u, v;
	u32 color;
	s16 x, y;
	u16 z, unused;
};

/* Texture coordinates and position with 16 bits, color with 32 bits, through mode. */
#define TYPE_MODEL (2u | 7u << 2 | 2u << 7)
#define TYPE_SCREEN (TYPE_MODEL | 1u << 23)
#define INDEX_BYTES (1u << 11)

/* Starts a new list. All settings go back to their first values. */
void begin(void);
void command(enum command number, u32 argument);
void command_float(enum command number, float value);
/* The first command gets the low bits of the address, and the second one the high bits. */
void command_address(enum command low, enum command high, const void *address, u32 stride);
u32 *list_end(void);
/* Sets the base, and then gives the address to the command. */
void go(enum command number, const void *address);

void clear(u32 color);
void draw(enum primitive primitive, u32 type, const struct vertex *vertices, int count);
void rectangle(int left, int top, int right, int bottom, u32 color, int depth);

/* Sets the matrices and the viewport for a vertex without through mode. A coordinate from -1 to 1
 * goes to the pixels 0 to 64, and Y goes up. `move` is added to X. */
void set_model(float move);

/* Ends the list and starts it. `stall` can be 0. Gives the number of the list. */
int start_list(u32 *stall, int callback);
/* Starts the list and waits for its end. */
void run(void);

/* The color without alpha. */
u32 pixel(int x, int y);
u32 alpha(int x, int y);
u32 count_pixels(u32 color);

#endif
