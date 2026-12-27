/* Groups E, J and L: pixels without a texture. */
#include "cases.h"
#include "list.h"
#include "vertices.h"

#define CLEAR_COLOR 0x80402010

/* The clear before each case writes the depth 0x7FFF, and the shapes have 0xBFFE. */
static void put_depth_test(enum comparison comparison, int has_writes)
{
    command(DEPTH_TEST, 1);
    command(DEPTH_COMPARISON, comparison);
    command(NO_DEPTH_WRITES, !has_writes);
}

static void put_blending(void)
{
    command(BLENDING, 1);
    command(BLEND_FUNCTION, 3 << 4 | 2); /* source alpha, and its inverse */
}

static void put_stencil_writes(void)
{
    command(STENCIL_TEST, 1);
    command(STENCIL_COMPARISON, 0xFF5500 | ALWAYS);
    command(STENCIL_OPERATION, 2 << 16 | 2 << 8 | 2); /* replace */
}

static void put_dithering(void)
{
    command(DITHER, 1);
    for (int row = 0; row < 4; row++)
        command(DITHER_ROW + row, 0x3D1F ^ row);
}

static void put_alpha_test(enum comparison comparison)
{
    command(ALPHA_TEST, 1);
    command(ALPHA_COMPARISON, 0xFF1000 | comparison);
}

static void put_color_test(void)
{
    command(COLOR_TEST, 1);
    command(COLOR_COMPARISON, NOT_EQUAL);
    command(COLOR_REFERENCE, 0x123456);
    command(COLOR_TEST_MASK, 0xFFFFFF);
}

static void put_logic(void)
{
    command(LOGIC, 1);
    command(LOGIC_OPERATION, 7); /* new or old: more draws give the same color */
}

void put_pixel_setting(enum pixel_setting setting)
{
    switch (setting) {
    case FLAT: break;
    case BLENDED: put_blending(); break;
    case DEPTH_PASSES: put_depth_test(GREATER_OR_EQUAL, 0); break;
    case DEPTH_WRITES: put_depth_test(GREATER_OR_EQUAL, 1); break;
    case DEPTH_FAILS: put_depth_test(LESS, 1); break;
    case ALPHA_PASSES: put_alpha_test(GREATER); break;
    case ALPHA_FAILS: put_alpha_test(LESS); break;
    case STENCIL_WRITES: put_stencil_writes(); break;
    case COLOR_TEST_PASSES: put_color_test(); break;
    case DITHERED: put_dithering(); break;
    case WITH_MASK: command(COLOR_MASK, 0x0F0F0F); break;
    case WITH_LOGIC: put_logic(); break;
    case COLORS_565: command(PIXEL_FORMAT, 0); break;
    case COLORS_5551: command(PIXEL_FORMAT, 1); break;
    }
}

static struct corner corner(float x, float y)
{
    struct corner found = {x, y, 0.5f, 0, 0};
    return found;
}

/* One rectangle with the size of the screen. */
static void put_screen(uint32_t type)
{
    vertices_begin(type, 0);
    vertex(corner(0, 0));
    vertex(corner(SCREEN_WIDTH, SCREEN_HEIGHT));
    work_begin();
    draw_vertices(RECTANGLES, 2);
    work_end();
}

void make_fill(uint32_t setting, uint32_t unused)
{
    (void)unused;
    put_pixel_setting(setting);
    put_screen(TYPE_SCREEN | COLOR);
}

/* The screen as two triangles. The color comes from the vertices. */
static void make_triangles(uint32_t is_smooth, uint32_t unused)
{
    (void)unused;
    command(SMOOTH_SHADING, is_smooth);
    vertices_begin(TYPE_SCREEN | COLOR, 0);
    vertex(corner(0, 0));
    vertex(corner(SCREEN_WIDTH, 0));
    vertex(corner(0, SCREEN_HEIGHT));
    vertex(corner(SCREEN_WIDTH, SCREEN_HEIGHT));
    work_begin();
    draw_vertices(TRIANGLE_STRIP, 4);
    work_end();
}

/* Fog needs a transformation. */
static void make_fog(uint32_t is_on, uint32_t unused)
{
    (void)unused;
    command(FOG, is_on);
    command_float(FOG_END, 0);
    command_float(FOG_SLOPE, 1);
    command(FOG_COLOR, 0x808080);
    put_screen(TYPE_FLOAT | COLOR);
}

/* The bits are those of command 0xD3. A usual program clears in strips of 64 pixels. The depth is
 * less than that of the shapes. */
void put_clear(uint32_t bits, uint32_t strip_width)
{
    uint32_t strips = 0;
    vertices_begin(TYPE_SCREEN | COLOR, 0);
    vertices_color(CLEAR_COLOR);
    for (uint32_t x = 0; x < SCREEN_WIDTH; x += strip_width, strips++) {
        uint32_t end = x + strip_width;
        struct corner first = {x, 0, 0, 0, 0};
        struct corner last = {end < SCREEN_WIDTH ? end : SCREEN_WIDTH, SCREEN_HEIGHT, 0, 0, 0};
        vertex(first);
        vertex(last);
    }
    command(CLEAR_MODE, bits << 8 | 1);
    draw_vertices(RECTANGLES, 2 * strips);
    command(CLEAR_MODE, 0);
}

void make_clear(uint32_t bits, uint32_t strip_width)
{
    work_begin();
    put_clear(bits, strip_width);
    work_end();
}

#define FILL(name, setting) {name, "pixel", FILL_PIXELS, make_fill, setting, 0, 0}
#define OTHER(name, make, value) {name, "pixel", FILL_PIXELS, make, value, 0, 0}
#define CLEAR(name, bits, width) {name, "pixel", FILL_PIXELS, make_clear, bits, width, 0}

const struct measured_case pixel_cases[] = {
    FILL("flat", FLAT),
    OTHER("triangles, flat", make_triangles, 0),
    OTHER("triangles, smooth", make_triangles, 1),
    FILL("buffer 565", COLORS_565),
    FILL("buffer 5551", COLORS_5551),
    FILL("blended", BLENDED),
    FILL("depth passes", DEPTH_PASSES),
    FILL("depth passes, writes", DEPTH_WRITES),
    FILL("depth fails", DEPTH_FAILS),
    FILL("alpha passes", ALPHA_PASSES),
    FILL("alpha fails", ALPHA_FAILS),
    FILL("stencil writes", STENCIL_WRITES),
    FILL("color test passes", COLOR_TEST_PASSES),
    OTHER("fog off, transformed", make_fog, 0),
    OTHER("fog on, transformed", make_fog, 1),
    FILL("dither", DITHERED),
    FILL("color mask", WITH_MASK),
    FILL("logic operation", WITH_LOGIC),
    {.make = 0},
};

const struct measured_case clear_cases[] = {
    CLEAR("clear color", 1, SCREEN_WIDTH),
    CLEAR("clear color, alpha", 3, SCREEN_WIDTH),
    CLEAR("clear depth", 4, SCREEN_WIDTH),
    CLEAR("clear all, wide", 7, SCREEN_WIDTH),
    CLEAR("clear all", 7, 64),
    {.make = 0},
};

const struct measured_case picture_cases[] = {
    {"flat", "pixel", FILL_PIXELS, make_fill, FLAT, 0, NO_PICTURE},
    {"8888", "pixel", TEXTURE_PIXELS, make_texture, T8888, 0, NO_PICTURE},
    {.make = 0},
};
