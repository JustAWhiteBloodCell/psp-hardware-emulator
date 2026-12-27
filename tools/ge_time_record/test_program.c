/* Runs the measurement on this computer for test_times.py. The model of the GE does not draw. It
 * reads each list, stops at an address outside the areas of the program, draws only the pixel (1, 1),
 * and adds invented costs:
 * 10 ns for a command, 40 for a vertex, 2 for a pixel, 1 for a pixel of a copy.
 * Arguments: a part, the number of lists before the GE stops, 0 for a GE without time, and the
 * clock of the CPU that the console refuses.
 * Build it with -no-pie, because a list has addresses of 28 bits. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "ge.h"
#include "list.h"
#include "measure.h"
#include "stream.h"
#include "vertices.h"

/* The center of the pixel (1, 1). */
#define PIXEL 1.5

enum { MEMORY = 0x200000, FIXED_TIME = 20, CALLS_OF_CPU = 3 };

static uint8_t memory[MEMORY] __attribute__((aligned(64)));
static uint32_t state[256];
static uint32_t clocks[2] = {222, 111};
static uint32_t refused_clock;
static int lists_left = -1, has_time = 1;
static double nanoseconds, pixel_depth;

static void stop(const char *reason, uint32_t value)
{
    fprintf(stderr, "%s: 0x%X\n", reason, value);
    exit(2);
}

int write_file(const void *data, uint32_t size)
{
    return fwrite(data, 1, size, stdout) == size;
}

uint8_t *graphics_memory(void)
{
    return memory;
}

uint32_t ge_address(const void *data)
{
    if ((uintptr_t)data >> 28 != 0)
        stop("the address has more than 28 bits", 0);
    return (uint32_t)(uintptr_t)data;
}

int show_picture(int is_on)
{
    (void)is_on;
    return 1;
}

int set_clock(uint32_t cpu, uint32_t bus)
{
    if (cpu == refused_clock)
        return 0;
    clocks[0] = cpu;
    clocks[1] = bus;
    return 1;
}

void read_clock(uint32_t *cpu, uint32_t *bus)
{
    *cpu = clocks[0];
    *bus = clocks[1];
}

void show_case(const char *name)
{
    (void)name;
}

static uint32_t with_base(uint32_t argument)
{
    return state[BASE] >> 16 << 24 | argument;
}

static uint32_t pair_address(enum command_number number)
{
    return (state[number + 1] >> 16 & 15) << 24 | state[number];
}

/* The program can only write into its own areas of the graphics memory, and into its RAM. */
static void examine_target(uint32_t address, uint32_t size, uint32_t area, uint32_t area_size)
{
    uint32_t start = ge_address(memory);
    int is_in_area = address >= start + area && address + size <= start + area + area_size;
    int is_in_graphics_memory = address + size > start && address < start + MEMORY;
    if (is_in_graphics_memory && !is_in_area)
        stop("a write is outside its area", address);
}

static uint32_t number_bytes(uint32_t size)
{
    static const uint8_t bytes[] = {0, 1, 2, 4};
    return bytes[size & 3];
}

static uint32_t round_up(uint32_t value, uint32_t step)
{
    return (value + step - 1) / step * step;
}

/* The position is the last part of a vertex. This is the offset of its end. */
static uint32_t position_end(uint32_t type, uint32_t *vertex_size)
{
    uint32_t color = type & COLOR ? 4 : 0, weight = number_bytes(type >> 9);
    uint32_t sizes[] = {weight, number_bytes(type), color, number_bytes(type >> 5),
                        number_bytes(type >> 7)};
    uint32_t counts[] = {(type >> 14 & 7) + 1, 2, 1, 3, 3};
    uint32_t place = 0, largest = 1;
    for (int i = 0; i < 5; i++) {
        if (sizes[i] == 0)
            continue;
        place = round_up(place, sizes[i]) + sizes[i] * counts[i];
        largest = sizes[i] > largest ? sizes[i] : largest;
    }
    *vertex_size = round_up(place, largest);
    return place;
}

/* X and Y in pixels, and the depth. The model knows floats, and 16 bits of the screen. */
static void read_position(uint32_t index, double position[3])
{
    uint32_t type = state[VERTEX_TYPE], size = number_bytes(type >> 7), step;
    uint32_t offset = position_end(type, &step) - 3 * size;
    const uint8_t *vertex = (uint8_t *)(uintptr_t)with_base(state[VERTEX_ADDRESS])
        + index * step + offset;
    if (type & SCREEN) {
        position[0] = ((const int16_t *)vertex)[0];
        position[1] = ((const int16_t *)vertex)[1];
        position[2] = ((const uint16_t *)vertex)[2];
    } else if (size == 4) {
        position[0] = (((const float *)vertex)[0] + 1) * SCREEN_WIDTH / 2;
        position[1] = (1 - ((const float *)vertex)[1]) * SCREEN_HEIGHT / 2;
        position[2] = 32767 * (1 + ((const float *)vertex)[2]);
    } else {
        position[0] = position[1] = position[2] = 0;
    }
}

static double side(const double a[3], const double b[3])
{
    return (b[0] - a[0]) * (PIXEL - a[1]) - (b[1] - a[1]) * (PIXEL - a[0]);
}

static int passes_depth_test(double depth)
{
    if (state[CLEAR_MODE] || !state[DEPTH_TEST])
        return 1;
    return state[DEPTH_COMPARISON] == LESS ? depth < pixel_depth : depth >= pixel_depth;
}

/* All textures have one color here. */
static uint32_t shape_color(uint32_t index)
{
    uint32_t type = state[VERTEX_TYPE], step, end = position_end(type, &step);
    if (state[TEXTURE] && !state[CLEAR_MODE])
        return 0x80555555;
    if (!(type & COLOR))
        return 0xFF000000 | state[AMBIENT];
    /* The color is directly before the position, because these types have no normal. */
    return *(uint32_t *)(uintptr_t)(with_base(state[VERTEX_ADDRESS]) + index * step + end
                                    - 3 * number_bytes(type >> 7) - 4);
}

static void draw_pixel(uint32_t last, double depth)
{
    if (!passes_depth_test(depth))
        return;
    if (state[CLEAR_MODE] & 0x400 || (state[DEPTH_TEST] && !state[NO_DEPTH_WRITES]))
        pixel_depth = depth;
    ((uint32_t *)(memory + COLORS))[BUFFER_STRIDE + 1] = shape_color(last);
}

static double shape_pixels(uint32_t primitive, uint32_t first)
{
    double a[3], b[3], c[3];
    if (primitive == POINTS)
        return 1;
    read_position(first, a);
    read_position(first + 1, b);
    if (primitive == LINES)
        return fmax(fabs(b[0] - a[0]), fabs(b[1] - a[1]));
    if (primitive == RECTANGLES) {
        if (a[0] < PIXEL && b[0] > PIXEL && a[1] < PIXEL && b[1] > PIXEL)
            draw_pixel(first + 1, b[2]);
        return fabs((b[0] - a[0]) * (b[1] - a[1]));
    }
    read_position(first + 2, c);
    if (side(a, b) > 0 && side(b, c) > 0 && side(c, a) > 0)
        draw_pixel(first + 2, c[2]);
    return fabs((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])) / 2;
}

static void draw(uint32_t argument)
{
    uint32_t count = argument & 0xFFFF, primitive = argument >> 16;
    static const uint8_t steps[] = {1, 2, 1, 3, 1, 1, 2}, more[] = {0, 1, 1, 2, 2, 2, 1};
    uint32_t size = BUFFER_STRIDE * SCREEN_HEIGHT;
    examine_target(pair_address(COLOR_BUFFER), size * 4, COLORS, DEPTHS - COLORS);
    examine_target(pair_address(DEPTH_BUFFER), size * 2, DEPTHS, TEXTURES - DEPTHS);
    nanoseconds += 40.0 * count;
    if (state[VERTEX_TYPE] & INDEX(FLOAT))
        return;
    for (uint32_t first = 0; first + more[primitive] < count; first += steps[primitive])
        nanoseconds += 2 * shape_pixels(primitive, first);
}

static void copy(uint32_t is_wide)
{
    uint32_t width = (state[COPY_SIZE] & 0x3FF) + 1, height = (state[COPY_SIZE] >> 10) + 1;
    uint32_t stride = state[COPY_TARGET + 1] & 0xFFFF;
    examine_target(pair_address(COPY_TARGET), stride * height * (is_wide ? 4 : 2), COPIES,
                   COPY_BYTES);
    if (width > stride)
        stop("a copy is wider than its stride", width);
    nanoseconds += width * height;
}

static void run_commands(const uint32_t *next, const uint32_t *end)
{
    while (next != end) {
        uint32_t number = *next >> 24, argument = *next & 0xFFFFFF;
        next++;
        state[number] = argument;
        nanoseconds += 10;
        if (number == DRAW)
            draw(argument);
        else if (number == COPY_START)
            copy(argument);
        else if (number == CALL)
            run_commands((const uint32_t *)(uintptr_t)with_base(argument), 0);
        else if (number == RETURN || number == END)
            return;
    }
}

int ge_run(const uint32_t *list, const uint32_t *end, const uint32_t *stall, uint32_t step,
           struct list_time *time)
{
    if (lists_left-- == 0)
        return 0;
    if (end[-1] >> 24 != END || end[-2] >> 24 != FINISH)
        stop("the list has no end", end[-1]);
    nanoseconds = 0;
    run_commands(list, end);
    if (stall != 0)
        nanoseconds += 1000.0 * CALLS_OF_CPU * ((end - stall) / step);
    time->finish = FIXED_TIME + (has_time ? lround(nanoseconds / 1000) : 0);
    time->done = time->finish + 5;
    return 1;
}

int main(int count, char **arguments)
{
    const struct part *part = count > 1 ? find_part(arguments[1]) : 0;
    if (part == 0)
        stop("the part does not exist", 0);
    lists_left = count > 2 ? atoi(arguments[2]) : -1;
    has_time = count <= 3 || atoi(arguments[3]) != 0;
    refused_clock = count > 4 ? atoi(arguments[4]) : 0;
    return !measure_part(part, 0x01050001, MEMORY);
}
