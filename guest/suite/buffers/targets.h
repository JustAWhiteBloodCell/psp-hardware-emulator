/* Color buffers and depth buffers with numbers. Each one has SIZE x SIZE pixels that the GE draws,
 * and a line has STRIDE pixels. The bytes after the drawn pixels of a line belong to no picture. */
#ifndef TARGETS_H
#define TARGETS_H

#include <psptypes.h>
#include "../graphics/draw.h"

enum { STRIDE = 128, PIXELS = SIZE * SIZE, TILE = 16, TILES = SIZE / TILE };
enum target_format { FORMAT_565, FORMAT_5551, FORMAT_4444, FORMAT_8888 };

#define COLOR_BITS 0xFFFFFFu

/* The address for a command of the GE. */
void *color_address(int number);
/* The same place for the CPU, without its cache. */
volatile u32 *colors(int number);
volatile u16 *depths(int number);

/* Starts a new list that draws into these buffers. */
void begin_target(int color, int depth);
void use_colors(int number, enum target_format format, int stride);
void use_depths(int number);

/* Draws tiles of TILE x TILE pixels, all with different colors. `set` selects the colors. */
void draw_tiles(int set);
u32 tile_color(int set, int x, int y);
/* Counts the correct pixels of a full buffer. */
u32 count_tiles(int number, int set);
/* Counts the pixels with this color in a part of a buffer. */
u32 count_part(int number, int left, int top, int right, int bottom, u32 color);
u32 count_color(int number, u32 color);

/* Draws a drawn buffer as a texture into the present buffer, at the same place. */
void draw_buffer(int number);
void draw_as_texture(int number, int stride, int is_swizzled);
/* Draws with all 32 bits of the color, also alpha. */
void rectangle_with_alpha(int left, int top, int right, int bottom, u32 value);
/* Draws one pixel with all its 32 bits. */
void draw_word(int x, int y, u32 value);

#endif
