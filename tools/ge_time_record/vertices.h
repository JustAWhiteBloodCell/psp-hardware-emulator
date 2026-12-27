/* Writes invented vertices for each vertex type.
 * See docs/hardware/graphics-engine.md#vertex-type */
#ifndef VERTICES_H
#define VERTICES_H

#include <stdint.h>

/* The three sizes of a number, for all parts except the color. */
enum number_size { BITS_8 = 1, BITS_16 = 2, FLOAT = 3 };

#define COORDINATES(size) (size)
#define COLOR (7 << 2)
#define NORMAL(size) ((size) << 5)
#define POSITION(size) ((size) << 7)
#define WEIGHTS(size, count) ((size) << 9 | ((count) - 1) << 14)
#define INDEX(size) ((size) << 11)
#define MORPH(count) (((count) - 1) << 18)
#define SCREEN (1 << 23) /* through mode */

/* X and Y are pixels, and U and V are texels of a texture with TEXTURE_SIDE texels. Z is from -1
 * to 1, also on the screen. The writer changes them to the numbers of the vertex type. */
#define TEXTURE_SIDE 256

struct corner {
    float x, y, z, u, v;
};

/* Removes all groups. */
void vertices_clear(void);
/* Starts a new group of vertices in the RAM, or in the graphics memory. */
void vertices_begin(uint32_t type, int in_graphics_memory);
void vertex(struct corner corner);
/* The next vertices of the group have this color, and not different ones. */
void vertices_color(uint32_t color);
/* Adds the type, the address and the draw to the list. */
void draw_vertices(int primitive, uint32_t count);
/* The same with indexes. The index of vertex i is i modulo 256. */
void draw_indexes(int primitive, uint32_t count);
int vertices_are_correct(void);

#endif
