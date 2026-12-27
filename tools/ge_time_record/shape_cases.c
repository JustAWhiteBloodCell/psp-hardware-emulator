/* Groups D and K: triangles and other shapes, with few and with many pixels. */
#include "cases.h"
#include "list.h"
#include "vertices.h"

enum { AREA = 256 };

/* The location of a shape, in a grid with places of 32 x 32 pixels. */
static struct corner place(uint32_t index)
{
    struct corner corner = {(index % 15) * 32, (index / 15 % 8) * 32, 0.5f, 0, 0};
    return corner;
}

static void put_corner(struct corner first, float x, float y)
{
    first.x += x;
    first.y += y;
    vertex(first);
}

static void draw_shapes(int primitive, uint32_t count)
{
    work_begin();
    draw_vertices(primitive, count);
    work_end();
}

/* Triangles with two equal sides. A type of 0 is that of the screen. */
void make_sides(uint32_t side, uint32_t type)
{
    vertices_begin(type ? type : TYPE_SCREEN, 0);
    for (uint32_t i = 0; i < SHAPES_IN_CALL; i++) {
        put_corner(place(i), 0, 0);
        put_corner(place(i), side, 0);
        put_corner(place(i), 0, side);
    }
    draw_shapes(TRIANGLES, 3 * SHAPES_IN_CALL);
}

/* The same number of triangles, all without pixels. A strip and a fan need fewer vertices. */
static void make_empty(uint32_t primitive, uint32_t count)
{
    vertices_begin(TYPE_FLOAT, 0);
    for (uint32_t i = 0; i < count; i++)
        put_corner(place(0), 1, 1);
    draw_shapes(primitive, count);
}

static void make_culled(uint32_t order, uint32_t unused)
{
    (void)unused;
    command(CULLING, 1);
    command(CULLING_ORDER, order);
    make_sides(8, TYPE_FLOAT);
}

/* The triangles are to the right of the screen. */
static void make_outside(uint32_t side, uint32_t unused)
{
    (void)unused;
    vertices_begin(TYPE_FLOAT, 0);
    for (uint32_t i = 0; i < SHAPES_IN_CALL; i++) {
        put_corner(place(i), SCREEN_WIDTH, 0);
        put_corner(place(i), SCREEN_WIDTH + side, 0);
        put_corner(place(i), SCREEN_WIDTH, side);
    }
    draw_shapes(TRIANGLES, 3 * SHAPES_IN_CALL);
}

/* One corner is before the near plane, and the GE cuts it off. */
static void make_cut(uint32_t side, uint32_t unused)
{
    (void)unused;
    command(DEPTH_CLAMP, 1);
    vertices_begin(TYPE_FLOAT, 0);
    for (uint32_t i = 0; i < SHAPES_IN_CALL; i++) {
        struct corner first = place(i);
        put_corner(first, side, 0);
        put_corner(first, 0, side);
        first.z = -1.5f;
        put_corner(first, 0, 0);
    }
    draw_shapes(TRIANGLES, 3 * SHAPES_IN_CALL);
}

/* Two triangles for each cell. */
static void make_area(uint32_t cells_x, uint32_t cells_y)
{
    float width = AREA / cells_x, height = AREA / cells_y;
    vertices_begin(TYPE_SCREEN, 0);
    for (uint32_t i = 0; i < cells_x * cells_y; i++) {
        struct corner first = {(i % cells_x) * width, (i / cells_x) * height, 0.5f, 0, 0};
        put_corner(first, 0, 0);
        put_corner(first, width, 0);
        put_corner(first, 0, height);
        put_corner(first, width, 0);
        put_corner(first, width, height);
        put_corner(first, 0, height);
    }
    draw_shapes(TRIANGLES, 6 * cells_x * cells_y);
}

static void make_rectangles(uint32_t side, uint32_t unused)
{
    (void)unused;
    vertices_begin(TYPE_SCREEN, 0);
    for (uint32_t i = 0; i < SHAPES_IN_CALL; i++) {
        put_corner(place(i), 0, 0);
        put_corner(place(i), side, side);
    }
    draw_shapes(RECTANGLES, 2 * SHAPES_IN_CALL);
}

static void make_lines(uint32_t length, uint32_t unused)
{
    (void)unused;
    vertices_begin(TYPE_SCREEN, 0);
    for (uint32_t i = 0; i < SHAPES_IN_CALL; i++) {
        put_corner(place(i), 0, 0);
        put_corner(place(i), length, length / 2);
    }
    draw_shapes(LINES, 2 * SHAPES_IN_CALL);
}

static void make_points(uint32_t count, uint32_t unused)
{
    (void)unused;
    vertices_begin(TYPE_SCREEN, 0);
    for (uint32_t i = 0; i < count; i++)
        put_corner(place(i), 0, 0);
    draw_shapes(POINTS, count);
}

#define SHAPE(name, unit, make, first, second) \
    {name, unit, SHAPES_IN_CALL, make, first, second, 0}
#define TRIANGLE(name, make, first, second) SHAPE(name, "shape", make, first, second)

const struct measured_case shape_cases[] = {
    TRIANGLE("empty triangles", make_empty, TRIANGLES, 3 * SHAPES_IN_CALL),
    TRIANGLE("empty strip", make_empty, TRIANGLE_STRIP, SHAPES_IN_CALL + 2),
    TRIANGLE("empty fan", make_empty, TRIANGLE_FAN, SHAPES_IN_CALL + 2),
    TRIANGLE("culling order 0", make_culled, 0, 0),
    TRIANGLE("culling order 1", make_culled, 1, 0),
    TRIANGLE("outside the screen", make_outside, 8, 0),
    TRIANGLE("at the near plane", make_cut, 8, 0),
    TRIANGLE("side 1", make_sides, 1, 0),
    TRIANGLE("side 2", make_sides, 2, 0),
    TRIANGLE("side 4", make_sides, 4, 0),
    TRIANGLE("side 8", make_sides, 8, 0),
    TRIANGLE("side 16", make_sides, 16, 0),
    TRIANGLE("side 32", make_sides, 32, 0),
    TRIANGLE("4 lights, side 1", make_lit_sides, 4, 1),
    TRIANGLE("4 lights, side 4", make_lit_sides, 4, 4),
    TRIANGLE("4 lights, side 8", make_lit_sides, 4, 8),
    TRIANGLE("4 lights, side 16", make_lit_sides, 4, 16),
    TRIANGLE("4 lights, side 32", make_lit_sides, 4, 32),
    {"area, 2 triangles", "area", 1, make_area, 1, 1, 0},
    {"area, 32 triangles", "area", 1, make_area, 4, 4, 0},
    {"area, 512 triangles", "area", 1, make_area, 16, 16, 0},
    {"area, 2048 triangles", "area", 1, make_area, 32, 32, 0},
    SHAPE("rectangles, side 1", "shape", make_rectangles, 1, 0),
    SHAPE("rectangles, side 8", "shape", make_rectangles, 8, 0),
    SHAPE("rectangles, side 32", "shape", make_rectangles, 32, 0),
    SHAPE("lines, 8 pixels", "shape", make_lines, 8, 0),
    SHAPE("lines, 32 pixels", "shape", make_lines, 32, 0),
    SHAPE("points", "shape", make_points, SHAPES_IN_CALL, 0),
    {.make = 0},
};
