/* README.md#sequence-of-the-depths tells what each section measures. */
#include "depths.h"
#include "file.h"
#include "ge.h"
#include "list.h"
#include "order.h"

#define RANGE 0x00200000
#define RANGES 4
#define AREA 0x10000 /* the bytes of the depths, which are one block for the largest width */
#define PART 32      /* the bytes that always stay together */
#define PARTS (AREA / PART)
#define PALETTE_PARTS 32
/* Our emulator stops at a palette in the other ranges, so the test there uses only the first one. */
#ifndef PALETTE_RANGES
#define PALETTE_RANGES RANGES
#endif
#define MOST_TIME 20000000 /* microseconds to the last draw */
#define USUAL_WIDTH 0x400
#define WIDTHS 5
#define FORMATS 2
#define FOLLOWS 0x80000000 /* the numbers after the first one are each larger by one */

enum {
    VERTEX_ADDRESS = 0x01,
    DRAW = 0x04,
    BASE = 0x10,
    VERTEX_TYPE = 0x12,
    TEXTURE_ON = 0x1E,
    DEPTH_TEST = 0x23,
    TEXTURE_ADDRESS = 0xA0,
    TEXTURE_STRIDE = 0xA8,
    PALETTE_ADDRESS = 0xB0,
    COPY_SOURCE = 0xB2,
    COPY_TARGET = 0xB4,
    TEXTURE_SIZE = 0xB8,
    TEXTURE_FORMAT = 0xC3,
    PALETTE_LOAD = 0xC4,
    PALETTE_FORMAT = 0xC5,
    TEXTURE_EFFECT = 0xC9,
    TEXTURE_FLUSH = 0xCB,
    PIXEL_FORMAT = 0xD2,
    DEPTH_COMPARISON = 0xDE,
    NO_DEPTH_WRITES = 0xE7,
    COPY_START = 0xEA,
    COPY_SIZE = 0xEE,
};

enum { BITS_16 = 0, BITS_32 = 3, INDEX_8 = 5, EQUAL = 2, REPLACE_ALL = 0x103 };

/* A location in pixels, and one in the texture. */
struct corner {
    float u, v, x, y, z;
};

/* All reads of one section. "done" counts the complete ones. */
struct reads {
    const char *name;
    uint32_t *records;
    uint32_t size; /* the records of one read */
    uint32_t done;
};

static uint32_t old_width;
static uint32_t places[WIDTHS * FORMATS][PARTS];
static uint32_t ranges[WIDTHS * FORMATS * (RANGES - 1)][PARTS];
static uint32_t passes[PARTS];
static uint32_t copies[2 * RANGES][PARTS];
static uint32_t textures[RANGES][PARTS];
static uint32_t palettes[RANGES][PALETTE_PARTS];

enum { WIDTH, PLACES, OTHER_RANGES, FORMAT, COPY, TEXTURE, PALETTE, SECTIONS };

static struct reads sections[SECTIONS] = {
    {"WIDTH", &old_width, 1, 0},
    {"PLACES", places[0], PARTS, 0},
    {"RANGES", ranges[0], PARTS, 0},
    {"FORMAT", passes, PARTS, 0},
    {"COPY", copies[0], PARTS, 0},
    {"TEXTURE", textures[0], PARTS, 0},
    {"PALETTE", palettes[0], PALETTE_PARTS, 0},
};

static struct {
    uint32_t outcome;
    uint32_t time; /* microseconds, to the restored width */
} result;

static uint32_t start;
static int is_time_over;

/* A new draw starts only if there is time. */
static int draw(void)
{
    is_time_over = ge_time() - start >= MOST_TIME;
    return !is_time_over && list_draw();
}

static uint32_t range(uint32_t number)
{
    return DEPTHS + number * RANGE;
}

static void clear(uint32_t address, uint32_t size)
{
    for (uint32_t i = 0; i < size; i += 4)
        ge_write(address + i, 0);
}

/* Each 32 bits get their number + 1. */
static void write_numbers(uint32_t address)
{
    for (uint32_t i = 0; i < AREA / 4; i++)
        ge_write(address + 4 * i, i + 1);
}

/* The first number of these 32 bytes, and FOLLOWS. A number has 2 or 4 bytes. */
static uint32_t read_part(uint32_t address, uint32_t size)
{
    uint32_t first = 0, follows = FOLLOWS;
    for (uint32_t i = 0; i < PART / 4; i++) {
        uint32_t word = ge_read(address + 4 * i);
        uint32_t low = size == 2 ? word & 0xFFFF : word;
        if (i == 0)
            first = low;
        uint32_t expected = first + i * 4 / size;
        if (low != expected || (size == 2 && word >> 16 != expected + 1))
            follows = 0;
    }
    return (first & ~FOLLOWS) | follows;
}

/* The next free place for a read of this section. */
static uint32_t *next_read(int section)
{
    struct reads *reads = &sections[section];
    return &reads->records[reads->size * reads->done++];
}

static void read_numbers(int section, uint32_t address, uint32_t size)
{
    uint32_t parts = sections[section].size;
    uint32_t *records = next_read(section);
    for (uint32_t i = 0; i < parts; i++)
        records[i] = read_part(address + PART * i, size);
}

static int draw_depths(uint32_t format)
{
    put_order();
    put(PIXEL_FORMAT, format);
    put_points(MOST_POINTS);
    return draw();
}

static int measure_width(uint32_t width)
{
    if (ge_set_width(width) < 0)
        return 0;
    for (int i = 0; i < FORMATS; i++) {
        clear(DEPTHS, AREA);
        if (!draw_depths(i == 0 ? BITS_16 : BITS_32))
            return 0;
        read_numbers(PLACES, DEPTHS, 2);
        for (uint32_t number = 1; number < RANGES; number++)
            read_numbers(OTHER_RANGES, range(number), 2);
    }
    return 1;
}

/* Bit n is 1 if pixel n of this group of 16 is drawn. */
static uint32_t drawn_pixels(uint32_t group)
{
    uint32_t pixels = 0;
    for (uint32_t i = 0; i < 16; i++)
        pixels |= (uint32_t)(ge_read(COLORS + 4 * (16 * group + i)) != 0) << i;
    return pixels;
}

/* Draws the depths with 16 bits, and then compares the same depths with 32 bits. */
static int measure_format(void)
{
    clear(DEPTHS, AREA);
    if (!draw_depths(BITS_16))
        return 0;
    clear(COLORS, 2 * AREA);
    put_order();
    put(PIXEL_FORMAT, BITS_32);
    put(DEPTH_COMPARISON, EQUAL);
    put(NO_DEPTH_WRITES, 1);
    put_points(MOST_POINTS);
    if (!draw())
        return 0;
    uint32_t *records = next_read(FORMAT);
    for (uint32_t i = 0; i < PARTS; i++)
        records[i] = drawn_pixels(i);
    return 1;
}

static void put_place(uint32_t command, uint32_t address)
{
    put(command, address);
    put(command + 1, address >> 24 << 16 | SIDE);
}

/* 32 lines of 512 pixels with 32 bits. */
static int copy(uint32_t source, uint32_t target)
{
    clear(target & ~(uint32_t)(RANGES * RANGE - RANGE), AREA);
    list_start(vertices, 0.0f, 0.0f);
    put_place(COPY_SOURCE, source);
    put_place(COPY_TARGET, target);
    put(COPY_SIZE, (AREA / 4 / SIDE - 1) << 10 | (SIDE - 1));
    put(COPY_START, 1);
    return draw();
}

static int measure_copies(void)
{
    write_numbers(DEPTHS);
    for (uint32_t i = 0; i < RANGES; i++) {
        if (!copy(range(i), COLORS))
            return 0;
        read_numbers(COPY, COLORS, 4);
    }
    write_numbers(COLORS);
    for (uint32_t i = 0; i < RANGES; i++) {
        if (!copy(COLORS, range(i)))
            return 0;
        read_numbers(COPY, DEPTHS, 4);
    }
    return 1;
}

static void put_texture(uint32_t address, uint32_t stride, uint32_t format, uint32_t size)
{
    put(TEXTURE_ON, 1);
    put(TEXTURE_ADDRESS, address);
    put(TEXTURE_STRIDE, address >> 24 << 16 | stride);
    put(TEXTURE_FORMAT, format);
    put(TEXTURE_SIZE, size);
    put(TEXTURE_EFFECT, REPLACE_ALL);
    put(TEXTURE_FLUSH, 0);
}

/* One rectangle that shows each texel in one pixel. It writes no depths. */
static int draw_texture(float width, float height)
{
    static struct corner corners[2] __attribute__((aligned(64)));
    corners[1] = (struct corner){width, height, width, height, 0.0f};
    uint32_t address = ge_address(corners);
    clear(COLORS, AREA);
    put(DEPTH_TEST, 0);
    put(PIXEL_FORMAT, BITS_32);
    put(VERTEX_TYPE, 0x800183); /* pixels, and floating point for the two locations */
    put(BASE, address >> 24 << 16);
    put(VERTEX_ADDRESS, address);
    put(DRAW, 6 << 16 | 2);
    return draw();
}

static int measure_textures(void)
{
    write_numbers(DEPTHS);
    for (uint32_t i = 0; i < RANGES; i++) {
        list_start(vertices, 0.0f, 0.0f);
        put_texture(range(i), SIDE, BITS_32, 5 << 8 | 9);
        if (!draw_texture(SIDE, AREA / 4 / SIDE))
            return 0;
        read_numbers(TEXTURE, COLORS, 4);
    }
    return 1;
}

/* A line of 256 pixels shows all colors of the palette. */
static int measure_palettes(void)
{
    static uint8_t indices[256] __attribute__((aligned(64)));
    for (uint32_t i = 0; i < sizeof indices; i++)
        indices[i] = (uint8_t)i;
    for (uint32_t i = 0; i < PALETTE_RANGES; i++) {
        list_start(vertices, 0.0f, 0.0f);
        put(PALETTE_ADDRESS, range(i));
        put(PALETTE_ADDRESS + 1, range(i) >> 24 << 16);
        put(PALETTE_FORMAT, 0xFF << 8 | BITS_32);
        put(PALETTE_LOAD, PALETTE_PARTS);
        put_texture(ge_address(indices), sizeof indices, INDEX_8, 8);
        if (!draw_texture(sizeof indices, 1))
            return 0;
        read_numbers(PALETTE, COLORS, 4);
    }
    return 1;
}

static int measure(void)
{
    static const uint32_t widths[WIDTHS] = {0, 0x200, 0x400, 0x800, 0x1000};
    for (int i = 0; i < WIDTHS; i++)
        if (!measure_width(widths[i]))
            return 0;
    return ge_set_width(USUAL_WIDTH) >= 0
        && measure_format()
        && measure_copies()
        && measure_textures()
        && measure_palettes();
}

/* The second call returns the width that the first one set. */
static int restore_width(uint32_t width)
{
    for (int i = 0; i < 2; i++)
        if (ge_set_width(width) >= 0 && ge_set_width(width) == (int)width)
            return 1;
    return 0;
}

static enum outcome measure_and_restore(void)
{
    int width = ge_set_width(0);
    if (width < 0)
        return GE_STOPPED;
    *next_read(WIDTH) = (uint32_t)width;
    int is_complete = measure();
    if (!restore_width((uint32_t)width))
        return WIDTH_IS_WRONG;
    if (is_complete)
        return ALL_READS;
    return is_time_over ? TIME_IS_OVER : GE_STOPPED;
}

enum outcome measure_depths(void)
{
    start = ge_time();
    result.outcome = measure_and_restore();
    result.time = ge_time() - start;
    return (enum outcome)result.outcome;
}

/* A section has only complete reads. */
int write_depths(void)
{
    if (!file_start() || !section_start("RESULT", 1, sizeof result / 4)
        || !section_words(&result.outcome, sizeof result / 4) || !section_end())
        return 0;
    for (int i = 0; i < SECTIONS; i++) {
        const struct reads *reads = &sections[i];
        uint32_t count = reads->size * reads->done;
        if (!section_start(reads->name, count, 1) || !section_words(reads->records, count)
            || !section_end())
            return 0;
    }
    return file_end();
}
