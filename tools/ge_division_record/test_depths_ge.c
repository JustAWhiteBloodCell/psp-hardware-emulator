/* Runs depths.c with a model of the graphics memory, for test_depths.py. The model has only the
 * commands of the run. Build it with -no-pie, because a list has addresses of 28 bits. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "depths.h"
#include "ge.h"
#include "list.h"
#include "test_commands.h"

#define START 0x04000000
#define SIZE 0x200000
#define FIRST_CHANGED 0x100000 /* the run promises to keep the bytes before this */
/* It is not the last width of the measurement, so a restore that fails is visible. */
#define OLD_WIDTH 0x800

/* RULE is the console of our page. In each other model, one part has the usual sequence. */
enum model { RULE, SIMPLE_DEPTHS, SIMPLE_RANGES, SIMPLE_PALETTE };

struct corner {
    float u, v, x, y, z;
};

static uint8_t memory[SIZE];
static uint32_t palette[256];
static uint32_t state[256];
static float projection[16];
static enum model model;
static uint32_t width = OLD_WIDTH;
static enum outcome outcome;
static uint32_t now, list_time = 1000;
static int lists_left = -1;
/* The calls that change the width, and those that the model refuses. */
static int width_calls, first_refused = -1, refused;

static void stop(const char *reason)
{
    fprintf(stderr, "%s\n", reason);
    exit(2);
}

int write_file(const void *data, uint32_t size)
{
    if (width != OLD_WIDTH && outcome != WIDTH_IS_WRONG)
        stop("the console does not have its width at the start of the file");
    return fwrite(data, 1, size, stdout) == size;
}

/* The two addresses are only for the lists. */
volatile uint16_t *ge_colors(void)
{
    return (volatile uint16_t *)COLORS;
}

volatile uint16_t *ge_depths(void)
{
    return (volatile uint16_t *)DEPTHS;
}

void ge_clear(void)
{
    stop("this run clears only the bytes that it uses");
}

uint32_t ge_address(const volatile void *data)
{
    if ((uintptr_t)data >> 28 != 0)
        stop("the address has more than 28 bits");
    return (uint32_t)(uintptr_t)data;
}

uint32_t ge_time(void)
{
    return now;
}

int ge_set_width(uint32_t new_width)
{
    uint32_t old = width;
    int call = width_calls++;
    if (first_refused >= 0 && call >= first_refused && call < first_refused + refused)
        return -1;
    width = new_width;
    return (int)old;
}

/* Moves bit "from" of the number to bit "to". */
static uint32_t move_bit(uint32_t number, int from, int to)
{
    return (number >> from & 1) << to;
}

static uint32_t rotate(uint32_t at)
{
    int low = 5, high = 4;
    if (width == 0)
        return (at & ~0x600u) | move_bit(at, 9, 10) | move_bit(at, 10, 9);
    for (uint32_t rest = width; rest > 32; rest /= 2)
        high++;
    uint32_t result = at;
    for (int bit = low; bit <= high; bit++) {
        int to = bit == high ? low : bit + 1;
        result = (result & ~(1u << to)) | move_bit(at, bit, to);
    }
    return result;
}

/* The byte of the memory that this offset shows in one of the four ranges. */
static uint32_t place(uint32_t range, uint32_t at)
{
    uint32_t changed = width == 0 ? 0x600 : 8 * width + 0x40;
    if (range == 3)
        at = rotate(at);
    return range % 2 == 1 ? at ^ changed : at;
}

static uint8_t *byte_at(uint32_t address)
{
    if (address < START)
        return (uint8_t *)(uintptr_t)address;
    uint32_t range = (address - START) / SIZE;
    if (range > 3)
        stop("the address is after the graphics memory");
    return &memory[place(model == SIMPLE_RANGES ? 0 : range, address % SIZE)];
}

/* A group of 4 bytes always stays together. */
static uint32_t read_word(uint32_t address)
{
    uint32_t word;
    memcpy(&word, byte_at(address), sizeof word);
    return word;
}

static void write_bytes(uint32_t address, uint32_t value, uint32_t size)
{
    if (address % SIZE < FIRST_CHANGED || address % size != 0)
        stop("the run writes to an incorrect address");
    memcpy(byte_at(address), &value, size);
}

uint32_t ge_read(uint32_t address)
{
    return read_word(address);
}

void ge_write(uint32_t address, uint32_t value)
{
    write_bytes(address, value, 4);
}

/* An address with its bits 24 to 27 in a different command. */
static uint32_t address_of(uint32_t low, uint32_t high)
{
    return state[low] | (state[high] >> 16 & 15) << 24;
}

static int has_32_bits(void)
{
    return (state[0xD2] & 3) == 3;
}

static uint8_t *depth_at(uint32_t x, uint32_t y)
{
    uint32_t at = address_of(0x9E, 0x9F) % SIZE + (y * (state[0x9F] & 0x7FC) + x) * 2;
    uint32_t range = model == SIMPLE_DEPTHS ? 0 : has_32_bits() ? 3 : 1;
    return &memory[place(range, at)];
}

static int is_depth_drawn(uint32_t x, uint32_t y, uint16_t depth)
{
    uint16_t old;
    if (state[0x23] == 0)
        return 1;
    memcpy(&old, depth_at(x, y), sizeof old);
    if (state[0xDE] == 2 && old != depth)
        return 0;
    if (state[0xDE] != 1 && state[0xDE] != 2)
        stop("the model has no such comparison");
    if (state[0xE7] == 0)
        memcpy(depth_at(x, y), &depth, sizeof depth);
    return 1;
}

static void draw(uint32_t x, uint32_t y, uint16_t depth, uint32_t color)
{
    if (x > (state[0xD5] & 1023) || y > state[0xD5] >> 10 || !is_depth_drawn(x, y, depth))
        return;
    uint32_t size = has_32_bits() ? 4 : 2;
    uint32_t at = address_of(0x9C, 0x9D) + (y * (state[0x9D] & 0x7FC) + x) * size;
    /* Without the stencil test, the GE does not change alpha. */
    if (size == 4)
        color = (read_word(at) & 0xFF000000) | (color & 0xFFFFFF);
    write_bytes(at, color, size);
}

static float number_at(uint32_t command)
{
    return from_bits(state[command] << 8);
}

static uint32_t on_screen(float value, int axis)
{
    return (uint32_t)(value * number_at(0x42 + axis) + number_at(0x45 + axis));
}

static void draw_points(uint32_t count)
{
    const struct vertex *vertex = (const void *)(uintptr_t)address_of(0x01, 0x10);
    if (state[0x12] != 0x180 || projection[11] != 0 || projection[15] != 1)
        stop("the model has no such points");
    for (; count > 0; count--, vertex++)
        draw(on_screen(vertex->x, 0), on_screen(vertex->y, 1), (uint16_t)on_screen(vertex->z, 2),
             0xFFFFFF);
}

static uint32_t texel(uint32_t u, uint32_t v)
{
    uint32_t at = v * (state[0xA8] & 0x7FF) + u;
    if (u >> (state[0xB8] & 15) != 0 || v >> (state[0xB8] >> 8) != 0)
        stop("the location is not in the texture");
    if (state[0xC3] == 3)
        return read_word(address_of(0xA0, 0xA8) + 4 * at);
    if (state[0xC3] != 5 || state[0xC5] != 0xFF03)
        stop("the model has no such texture");
    return palette[*byte_at(address_of(0xA0, 0xA8) + at)];
}

static void draw_rectangle(void)
{
    const struct corner *corners = (const void *)(uintptr_t)address_of(0x01, 0x10);
    if (state[0x12] != 0x800183 || state[0x1E] != 1 || state[0xC9] != 0x103)
        stop("the model has no such rectangle");
    if (memcmp(&corners[0], &(struct corner){0}, sizeof *corners) != 0
        || corners[1].u != corners[1].x || corners[1].v != corners[1].y)
        stop("a texel does not have the size of a pixel");
    for (uint32_t y = 0; y < (uint32_t)corners[1].y; y++)
        for (uint32_t x = 0; x < (uint32_t)corners[1].x; x++)
            draw(x, y, 0, texel(x, y));
}

static void copy(void)
{
    uint32_t columns = (state[0xEE] & 1023) + 1, lines = (state[0xEE] >> 10) + 1;
    if (state[0xEA] != 1 || state[0xEB] != 0 || state[0xEC] != 0)
        stop("the model has no such copy");
    for (uint32_t y = 0; y < lines; y++)
        for (uint32_t x = 0; x < columns; x++) {
            uint32_t from = address_of(0xB2, 0xB3) + (y * (state[0xB3] & 0x7FF) + x) * 4;
            uint32_t to = address_of(0xB4, 0xB5) + (y * (state[0xB5] & 0x7FF) + x) * 4;
            write_bytes(to, read_word(from), 4);
        }
}

static void load_palette(uint32_t blocks)
{
    uint32_t address = address_of(0xB0, 0xB1);
    for (uint32_t i = 0; i < 8 * blocks; i++) {
        uint32_t at = address + 4 * i;
        palette[i] = read_word(model == SIMPLE_PALETTE ? START + at % SIZE : at);
    }
}

static void run(uint32_t command, uint32_t argument)
{
    if (!is_known_command(command))
        stop("the list has an unknown command");
    state[command] = argument;
    if (command == 0x3F)
        projection[state[0x3E]++ % 16] = from_bits(argument << 8);
    if (command == 0xC4)
        load_palette(argument);
    if (command == 0xEA)
        copy();
    if (command == 0x04 && argument >> 16 == 0)
        draw_points(argument);
    else if (command == 0x04 && argument == (6 << 16 | 2))
        draw_rectangle();
    else if (command == 0x04)
        stop("the model has no such shape");
}

int ge_run(const uint32_t *list, uint32_t count)
{
    now += list_time;
    if (lists_left-- == 0)
        return 0;
    if (list[count - 1] >> 24 != 0x0C || list[count - 2] >> 24 != 0x0F)
        stop("the list has no end");
    /* list.c writes 0 to each setting. Only the number of a copy is not a setting there. */
    for (uint32_t i = 0; i < count - 2; i++)
        run(list[i] >> 24, list[i] & 0xFFFFFF);
    return 1;
}

/* The arguments are the model, the number of lists before the GE stops, the time of a list, the
 * first call for a width that the model refuses, and the number of these calls. */
int main(int count, char **arguments)
{
    model = count > 1 ? (enum model)atoi(arguments[1]) : RULE;
    if (count > 2)
        lists_left = atoi(arguments[2]);
    if (count > 3)
        list_time = (uint32_t)atoi(arguments[3]);
    if (count > 5) {
        first_refused = atoi(arguments[4]);
        refused = atoi(arguments[5]);
    }
    outcome = measure_depths();
    if ((width == OLD_WIDTH) == (outcome == WIDTH_IS_WRONG))
        stop("the outcome does not tell the width of the console");
    return !write_depths();
}
