/* Points that show the sequence of the depths: the depth of each pixel is its number + 1. */
#ifndef ORDER_H
#define ORDER_H

#include "list.h"

#define MOST_POINTS 0x8000

extern struct vertex vertices[MOST_POINTS];

/* The coordinate that gives this pixel in the usual viewport. */
float at_pixel(uint32_t pixel, float w);
struct vertex point(uint32_t number, float z);
/* Starts a list that draws 512 x 64 pixels. */
void put_order(void);

#endif
