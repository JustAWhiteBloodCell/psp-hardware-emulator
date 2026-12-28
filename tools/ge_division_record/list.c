#include "list.h"
#include "ge.h"

#define MOST_COMMANDS 0x10000
#define FLOAT_POSITIONS 0x180
#define WHITE 0xFFFFFF
#define LAST_PIXEL ((SIDE - 1) << 10 | (SIDE - 1))

enum {
    VERTEX_ADDRESS = 0x01,
    DRAW = 0x04,
    END = 0x0C,
    FINISH = 0x0F,
    BASE = 0x10,
    VERTEX_TYPE = 0x12,
    REGION_END = 0x16,
    DEPTH_TEST = 0x23,
    WORLD = 0x3A,
    VIEW = 0x3C,
    PROJECTION = 0x3E,
    VIEWPORT = 0x42,
    AMBIENT_COLOR = 0x55,
    AMBIENT_ALPHA = 0x58,
    COLOR_BUFFER = 0x9C,
    DEPTH_BUFFER = 0x9E,
    SCISSOR_END = 0xD5,
    LAST_DEPTH = 0xD7,
    DEPTH_COMPARISON = 0xDE,
};

static uint32_t list[MOST_COMMANDS] __attribute__((aligned(64)));
static uint32_t length;

uint32_t to_bits(float number)
{
    union { float number; uint32_t bits; } both = {number};
    return both.bits;
}

float from_bits(uint32_t bits)
{
    union { uint32_t bits; float number; } both = {bits};
    return both.number;
}

float shorten(float number)
{
    return from_bits(to_bits(number) & ~0xFFu);
}

void put(uint32_t command, uint32_t argument)
{
    /* The last two places are for the end of the list. */
    if (length < MOST_COMMANDS - 2)
        list[length++] = command << 24 | (argument & 0xFFFFFF);
}

void put_float(uint32_t command, float number)
{
    put(command, to_bits(number) >> 8);
}

void put_viewport(int axis, float scale, float center)
{
    put_float(VIEWPORT + axis, scale);
    put_float(VIEWPORT + 3 + axis, center);
}

void put_projection(uint32_t index, float number)
{
    put(PROJECTION, index);
    put_float(PROJECTION + 1, number);
}

static void put_identity(uint32_t select, int rows)
{
    put(select, 0);
    for (int i = 0; i < 4 * rows; i++)
        put_float(select + 1, i / rows == i % rows ? 1.0f : 0.0f);
}

static void put_buffer(uint32_t command, uint32_t address)
{
    put(command, address);
    put(command + 1, address >> 24 << 16 | SIDE);
}

/* 0 is "off" for each switch. These commands only keep their number, or clear a cache. The first
 * two are the vertex type and the offset of all addresses. */
static void clear_settings(void)
{
    static const struct { uint8_t first, last; } settings[] = {
        {0x12, 0x13}, {0x15, 0x28}, {0x2C, 0x33}, {0x36, 0x38}, {0x42, 0x4D}, {0x50, 0x51},
        {0x53, 0x58}, {0x5B, 0xB5}, {0xB8, 0xC3}, {0xC5, 0xD0}, {0xD2, 0xE9},
    };
    for (uint32_t i = 0; i < sizeof settings / sizeof settings[0]; i++)
        for (uint32_t command = settings[i].first; command <= settings[i].last; command++)
            put(command, 0);
}

void list_start(const struct vertex *vertices, float slope, float constant)
{
    uint32_t address = ge_address(vertices);
    length = 0;
    clear_settings();
    put(VERTEX_TYPE, FLOAT_POSITIONS);
    put(BASE, address >> 24 << 16);
    put(VERTEX_ADDRESS, address);
    put_buffer(COLOR_BUFFER, ge_address(ge_colors()));
    put_buffer(DEPTH_BUFFER, ge_address(ge_depths()));
    put(REGION_END, LAST_PIXEL);
    put(SCISSOR_END, LAST_PIXEL);
    put(LAST_DEPTH, 0xFFFF);
    put(DEPTH_TEST, 1);
    put(DEPTH_COMPARISON, 1); /* always */
    put(AMBIENT_COLOR, WHITE);
    put(AMBIENT_ALPHA, 0xFF);
    put_identity(WORLD, 3);
    put_identity(VIEW, 3);
    put_identity(PROJECTION, 4);
    put_projection(10, slope);
    put_projection(11, 1.0f);
    put_projection(14, constant);
    put_projection(15, 0.0f);
    put_viewport(0, SIDE / 2, SIDE / 2);
    put_viewport(1, SIDE / 2, SIDE / 2);
}

void put_points(uint32_t count)
{
    put(DRAW, count);
}

void put_triangle(void)
{
    put(DRAW, 3 << 16 | 3);
}

int list_draw(void)
{
    if (length >= MOST_COMMANDS - 2)
        return 0;
    list[length++] = FINISH << 24;
    list[length++] = (uint32_t)END << 24;
    return ge_run(list, length);
}

int list_run(void)
{
    ge_clear();
    return list_draw();
}
