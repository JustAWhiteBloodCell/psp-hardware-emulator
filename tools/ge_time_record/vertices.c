#include "vertices.h"
#include "ge.h"
#include "list.h"

enum { MOST_INDEXES = 1024, DEPTH_SCALE = 32767 };

static uint8_t memory[VERTEX_BYTES] __attribute__((aligned(64)));
static uint8_t indexes_8[MOST_INDEXES] __attribute__((aligned(64)));
static uint16_t indexes_16[MOST_INDEXES] __attribute__((aligned(64)));
static uint8_t *start;
/* `place` is the offset in the memory of all groups. */
static uint8_t *base;
static uint32_t place, type, number, color, is_too_long;

void vertices_clear(void)
{
    place = 0;
    is_too_long = 0;
}

static void align(uint32_t size)
{
    place = (place + size - 1) & ~(size - 1);
}

void vertices_begin(uint32_t new_type, int in_graphics_memory)
{
    align(16);
    base = in_graphics_memory ? graphics_memory() + VERTICES : memory;
    start = base + place;
    type = new_type;
    number = 0;
    color = 0;
}

void vertices_color(uint32_t new_color)
{
    color = new_color;
}

static uint32_t bits(uint32_t shift, uint32_t mask)
{
    return type >> shift & mask;
}

static void put(uint32_t value, uint32_t size)
{
    align(size);
    if (place + size > VERTEX_BYTES) {
        is_too_long = 1;
        return;
    }
    if (size == 1)
        base[place] = value;
    else if (size == 2)
        *(uint16_t *)(base + place) = value;
    else
        *(uint32_t *)(base + place) = value;
    place += size;
}

/* 1 is 128 with 8 bits and 32768 with 16 bits. */
static void put_number(uint32_t size, float value)
{
    union { float value; uint32_t bits; } both = {value};
    if (size == BITS_8)
        put((int32_t)(value * 128), 1);
    else if (size == BITS_16)
        put((int32_t)(value * 32768), 2);
    else
        put(both.bits, 4);
}

/* A number of the screen is an integer in 16 bits. */
static void put_screen_number(uint32_t size, float value)
{
    if (size == BITS_16)
        put((int32_t)value, 2);
    else
        put_number(size, value);
}

static void put_coordinates(const struct corner *corner)
{
    uint32_t size = bits(0, 3);
    if (size == 0)
        return;
    if (type & SCREEN) {
        put_screen_number(size, corner->u);
        put_screen_number(size, corner->v);
        return;
    }
    put_number(size, corner->u / TEXTURE_SIDE);
    put_number(size, corner->v / TEXTURE_SIDE);
}

static void put_normal(void)
{
    uint32_t size = bits(5, 3);
    if (size == 0)
        return;
    put_number(size, 0);
    put_number(size, 0);
    put_number(size, 0.5f);
}

static void put_position(const struct corner *corner)
{
    uint32_t size = bits(7, 3);
    if (type & SCREEN) {
        put_screen_number(size, corner->x);
        put_screen_number(size, corner->y);
        put_screen_number(size, DEPTH_SCALE * (1 + corner->z));
        return;
    }
    put_number(size, corner->x / (SCREEN_WIDTH / 2) - 1);
    put_number(size, 1 - corner->y / (SCREEN_HEIGHT / 2));
    put_number(size, corner->z);
}

static uint32_t largest_element(void)
{
    static const uint8_t bytes[] = {1, 1, 2, 4};
    uint32_t largest = type & COLOR ? 4 : 1;
    for (uint32_t shift = 0; shift < 11; shift += shift == 0 ? 5 : 2)
        if (bytes[bits(shift, 3)] > largest)
            largest = bytes[bits(shift, 3)];
    return largest;
}

/* If no color is selected, the colors are different. Alpha is approximately a half. */
static uint32_t color_of(uint32_t index)
{
    return color ? color : 0x80000000 | (index * 0x3B1D7F & 0xFFFFFF);
}

void vertex(struct corner corner)
{
    uint32_t weights = bits(9, 3) ? bits(14, 7) + 1 : 0;
    for (uint32_t morph = 0; morph <= bits(18, 7); morph++) {
        for (uint32_t i = 0; i < weights; i++)
            put_number(bits(9, 3), 1.0f / weights);
        put_coordinates(&corner);
        if (type & COLOR)
            put(color_of(number), 4);
        put_normal();
        put_position(&corner);
        align(largest_element());
    }
    number++;
}

void draw_vertices(int primitive, uint32_t count)
{
    command(VERTEX_TYPE, type);
    command_with_base(VERTEX_ADDRESS, start);
    command(DRAW, (uint32_t)primitive << 16 | count);
}

void draw_indexes(int primitive, uint32_t count)
{
    for (uint32_t i = 0; i < MOST_INDEXES; i++) {
        indexes_8[i] = i;
        indexes_16[i] = i % 256;
    }
    is_too_long |= count > MOST_INDEXES;
    const void *indexes = bits(11, 3) == BITS_8 ? (void *)indexes_8 : (void *)indexes_16;
    command_with_base(INDEX_ADDRESS, indexes);
    draw_vertices(primitive, count);
}

int vertices_are_correct(void)
{
    return !is_too_long;
}
