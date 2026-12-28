#include "order.h"
#include "ge.h"

/* The distance from the start of a pixel. It is far from the start and from the center. */
#define IN_PIXEL 0.25f

struct vertex vertices[MOST_POINTS] __attribute__((aligned(64)));

float at_pixel(uint32_t pixel, float w)
{
    return ((float)pixel + IN_PIXEL - SIDE / 2) / (SIDE / 2) * w;
}

struct vertex point(uint32_t number, float z)
{
    return (struct vertex){at_pixel(number % SIDE, z), at_pixel(number / SIDE, z), z};
}

void put_order(void)
{
    for (uint32_t i = 0; i < MOST_POINTS; i++) {
        vertices[i] = point(i, 1.0f);
        vertices[i].z = (float)(i + 1) / 0x10000;
    }
    list_start(vertices, 1.0f, 0.0f);
    put_projection(11, 0.0f);
    put_projection(15, 1.0f);
    put_viewport(2, 0x10000, 0.0f);
}
