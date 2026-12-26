/* Draws one figure on the old color, and compares all pixels of the buffer. */
#ifndef FIGURE_H
#define FIGURE_H

#include "../graphics/draw.h"

#define OLD 0x112233u
#define COLOR 0x3060C0u
#define WHITE 0xFFFFFFu

enum { ALL_PIXELS = SIZE * SIZE };

/* A pixel of the buffer as a position in model coordinates of 16 bits, with set_model(0). The
 * largest X is 63 and the smallest Y is 1. */
#define MODEL_X(pixel) (((pixel) - SIZE / 2) * 1024)
#define MODEL_Y(pixel) ((SIZE / 2 - (pixel)) * 1024)

/* Starts a list with the old color and the usual matrices. */
void begin_figure(void);
void command_vector(enum command number, float x, float y, float z);
/* One light from this direction. A surface that it meets directly is white, and one that it does
 * not meet is black. */
void set_light(float x, float y, float z);
/* Draws with the command and its argument, and waits for the end. */
void draw_figure(enum command number, u32 argument, u32 type, const void *vertices);

/* The number of correct pixels, if a rectangle of this color is the only change. */
u32 count_correct(u32 color, int left, int top, int right, int bottom);

#endif
