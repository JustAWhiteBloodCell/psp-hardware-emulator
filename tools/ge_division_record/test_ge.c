/* Runs record.c with a small model of the GE, for test_measurement.py. The model has only the
 * commands of list.c, and a division without an error. Build it with -no-pie, because a list has
 * addresses of 28 bits. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "ge.h"
#include "list.h"
#include "record.h"
#include "test_commands.h"

struct corner {
    double x, y, z, w;
};

static uint16_t colors[SIDE * SIDE], depths[SIDE * SIDE];
static uint32_t state[256];
static float projection[16];
static const struct vertex *next_vertex;
static uint32_t address_offset;
static int lists_left = -1;

static void stop(const char *reason)
{
    fprintf(stderr, "%s\n", reason);
    exit(2);
}

int write_file(const void *data, uint32_t size)
{
    return fwrite(data, 1, size, stdout) == size;
}

volatile uint16_t *ge_colors(void)
{
    return colors;
}

volatile uint16_t *ge_depths(void)
{
    return depths;
}

void ge_clear(void)
{
    memset(colors, 0, sizeof colors);
    memset(depths, 0, sizeof depths);
}

uint32_t ge_address(const volatile void *data)
{
    if ((uintptr_t)data >> 28 != 0)
        stop("the address has more than 28 bits");
    return (uint32_t)(uintptr_t)data;
}

static double cut(double number, int bits)
{
    int exponent;
    double part = frexp(number, &exponent);
    return ldexp(trunc(ldexp(part, bits)), exponent - bits);
}

static double number_at(uint32_t command)
{
    return from_bits(state[command] << 8);
}

/* The smaller number loses the bits below the last bit of the larger one. */
static double add(double first, double second)
{
    double largest = fmax(fabs(first), fabs(second));
    if (largest == 0)
        return 0;
    double bit = ldexp(1, ilogb(largest) - 15);
    return (trunc(first / bit) + trunc(second / bit)) * bit;
}

static double on_screen(double value, double w, int axis)
{
    double part = cut(value * cut(1 / w, 16), 16);
    return add(cut(part * number_at(0x42 + axis), 16), number_at(0x45 + axis));
}

static struct corner read_corner(void)
{
    struct vertex vertex = *next_vertex++;
    double x = cut(vertex.x, 16), y = cut(vertex.y, 16), z = cut(vertex.z, 16);
    if (projection[0] != 1 || projection[5] != 1)
        stop("the model has no such projection");
    return (struct corner){x, y, cut(z * projection[10] + projection[14], 16),
                           cut(z * projection[11] + projection[15], 16)};
}

static int is_in_scissor(int x, int y)
{
    int last_x = state[0xD5] & 1023, last_y = state[0xD5] >> 10 & 1023;
    return x >= 0 && y >= 0 && x <= last_x && y <= last_y;
}

/* X and Y in 1/16 pixel, after the screen offset. */
static int steps_at(struct corner corner, int axis)
{
    double value = on_screen(axis == 0 ? corner.x : corner.y, corner.w, axis);
    return (int)floor(value * 16) - (int)state[0x4C + axis];
}

static void draw(int x, int y, double depth)
{
    if (!is_in_scissor(x, y))
        return;
    colors[y * SIDE + x] = state[0x55] & 0xFFFF;
    depths[y * SIDE + x] = (uint16_t)depth;
}

static void draw_point(struct corner corner)
{
    if (fabs(corner.x) > corner.w || fabs(corner.y) > corner.w || fabs(corner.z) > corner.w)
        return;
    double depth = floor(on_screen(corner.z, corner.w, 2));
    if (depth >= 0 && depth < 65536)
        draw(steps_at(corner, 0) >> 4, steps_at(corner, 1) >> 4, depth);
}

static double mix(double first, double second, double part)
{
    return cut(first + (second - first) * part, 16);
}

/* The first position after the screen coordinates. */
#define SCREEN_END (4095 + 15.5 / 16)

/* The part of a triangle that is not before the plane Z = -W. */
static int cut_triangle(const struct corner corners[3], struct corner out[4])
{
    int count = 0;
    for (int i = 0; i < 3; i++) {
        struct corner a = corners[i], b = corners[(i + 1) % 3];
        double start = a.z + a.w, end = b.z + b.w;
        if (start >= 0)
            out[count++] = a;
        if ((start < 0) != (end < 0)) {
            /* The two new corners have the same X only if each calculation starts inside. */
            struct corner inside = start < 0 ? b : a, outside = start < 0 ? a : b;
            double part = fmax(start, end) / fabs(start - end);
            out[count++] = (struct corner){
                mix(inside.x, outside.x, part), mix(inside.y, outside.y, part),
                mix(inside.z, outside.z, part), mix(inside.w, outside.w, part)};
        }
    }
    return count;
}

/* The left and the top sides are in the triangle. */
static int is_inside(const int x[3], const int y[3], int at_x, int at_y)
{
    for (int i = 0; i < 3; i++) {
        long dx = x[(i + 1) % 3] - x[i], dy = y[(i + 1) % 3] - y[i];
        long side = dx * (at_y - y[i]) - dy * (at_x - x[i]);
        if (side < 0 || (side == 0 && !(dy < 0 || (dy == 0 && dx > 0))))
            return 0;
    }
    return 1;
}

static void fill(const struct corner corners[3])
{
    int x[3], y[3];
    for (int i = 0; i < 3; i++) {
        x[i] = steps_at(corners[i], 0);
        y[i] = steps_at(corners[i], 1);
    }
    long area = (long)(x[1] - x[0]) * (y[2] - y[0]) - (long)(x[2] - x[0]) * (y[1] - y[0]);
    if (area < 0) {
        int old_x = x[1], old_y = y[1];
        x[1] = x[2], y[1] = y[2];
        x[2] = old_x, y[2] = old_y;
    }
    int middle = y[0] >> 4;
    for (int line = middle - 2; area != 0 && line <= middle + 2; line++)
        for (int column = 0; column < SIDE; column++)
            if (is_inside(x, y, column * 16 + 8, line * 16 + 8))
                draw(column, line, 0);
}

static int is_outside_screen(struct corner corner)
{
    double x = on_screen(corner.x, corner.w, 0), y = on_screen(corner.y, corner.w, 1);
    return x < 0 || y < 0 || x >= SCREEN_END || y >= SCREEN_END;
}

/* Steps 1 and 3 in docs/hardware/graphics-engine.md#clipping. */
static int is_removed(const struct corner corners[3])
{
    int above[3] = {0}, below[3] = {0};
    for (int i = 0; i < 3; i++) {
        struct corner corner = corners[i];
        const double places[3] = {corner.x, corner.y, corner.z};
        if (corner.z + corner.w >= 0 && is_outside_screen(corner))
            return 1;
        for (int axis = 0; axis < 3; axis++) {
            above[axis] += places[axis] > corner.w;
            below[axis] += -places[axis] > corner.w;
        }
    }
    for (int axis = 0; axis < 3; axis++)
        if (above[axis] == 3 || below[axis] == 3)
            return 1;
    return 0;
}

static void draw_triangle(void)
{
    struct corner corners[3], shape[4];
    for (int i = 0; i < 3; i++)
        corners[i] = read_corner();
    if (state[0x1C] != 1)
        stop("the model draws a triangle only with the clamp");
    if (is_removed(corners))
        return;
    int count = cut_triangle(corners, shape);
    for (int i = 2; i < count; i++)
        fill((struct corner[3]){shape[0], shape[i - 1], shape[i]});
}

static void draw_primitive(uint32_t argument)
{
    uint32_t count = argument & 0xFFFF;
    if (argument >> 16 == 3)
        draw_triangle();
    for (uint32_t i = 0; argument >> 16 == 0 && i < count; i++)
        draw_point(read_corner());
}

static void run(const uint32_t *place, uint32_t command, uint32_t argument)
{
    if (!is_known_command(command))
        stop("the list has an unknown command");
    state[command] = argument;
    if (command == 0x13)
        address_offset = argument << 8;
    if (command == 0x14)
        address_offset = ge_address(place);
    if (command == 0x01)
        next_vertex = (const void *)(uintptr_t)((state[0x10] >> 16 << 24 | argument)
                                                + address_offset);
    if (command == 0x04)
        draw_primitive(argument);
    if (command == 0x3F)
        projection[state[0x3E]++ % 16] = from_bits(argument << 8);
}

int ge_run(const uint32_t *list, uint32_t count)
{
    if (lists_left-- == 0)
        return 0;
    if (list[count - 1] >> 24 != 0x0C || list[count - 2] >> 24 != 0x0F)
        stop("the list has no end");
    for (uint32_t i = 0; i < count - 2; i++)
        run(&list[i], list[i] >> 24, list[i] & 0xFFFFFF);
    return 1;
}

/* The second argument is the number of lists before the GE stops. */
int main(int count, char **arguments)
{
    if (count > 2)
        lists_left = atoi(arguments[2]);
    return !record(count > 1 && strcmp(arguments[1], "full") == 0 ? FULL : SHORT);
}
