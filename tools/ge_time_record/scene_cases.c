/* Two invented scenes, and the cases that predict their time. times.py has the amounts. */
#include "cases.h"
#include "list.h"
#include "vertices.h"

enum { SIDE = 16, SPRITES = 96, SPRITE_SIDE = 32 };

static struct corner corner(float x, float y, float u, float v)
{
    struct corner found = {x, y, 0.5f, u, v};
    return found;
}

static void put_scene_state(uint32_t is_3d, uint32_t unused)
{
    (void)unused;
    put_texture(T8, is_3d ? LINEAR : WITH_BLENDING);
    if (is_3d)
        put_pixel_setting(DEPTH_WRITES);
}

/* The pixels of a scene as one large rectangle. */
static void make_scene_pixels(uint32_t is_3d, uint32_t unused)
{
    put_scene_state(is_3d, unused);
    vertices_begin(TYPE_SCREEN_TEXTURE, 0);
    vertex(corner(0, 0, 0, 0));
    vertex(corner(256, 256, 256, 256));
    work_begin();
    draw_vertices(RECTANGLES, 2);
    work_end();
}

static void draw_triangles(void)
{
    vertices_begin(TYPE_SCENE, 0);
    for (int i = 0; i < SHAPES_IN_CALL; i++) {
        float x = i % 30 * SIDE, y = i / 30 % 17 * SIDE;
        float u = i % 15 * SIDE, v = i / 15 % 15 * SIDE;
        vertex(corner(x, y, u, v));
        vertex(corner(x + SIDE, y, u + SIDE, v));
        vertex(corner(x, y + SIDE, u, v + SIDE));
    }
    draw_vertices(TRIANGLES, 3 * SHAPES_IN_CALL);
}

static void make_3d(uint32_t first, uint32_t second)
{
    (void)first;
    put_lights(1, 0);
    put_scene_state(1, second);
    work_begin();
    put_clear(7, 64);
    command(PALETTE_LOAD, 32);
    draw_triangles();
    work_end();
}

static void make_2d(uint32_t first, uint32_t second)
{
    (void)first;
    put_scene_state(0, second);
    vertices_begin(TYPE_SCREEN_TEXTURE, 0);
    for (int i = 0; i < SPRITES; i++) {
        float x = i % 15 * SPRITE_SIDE, y = i / 15 * SPRITE_SIDE;
        float u = i % 7 * SPRITE_SIDE, v = i % 5 * SPRITE_SIDE;
        vertex(corner(x, y, u, v));
        vertex(corner(x + SPRITE_SIDE, y + SPRITE_SIDE, u + SPRITE_SIDE, v + SPRITE_SIDE));
    }
    work_begin();
    command(PALETTE_LOAD, 32);
    draw_vertices(RECTANGLES, 2 * SPRITES);
    work_end();
}

const struct measured_case scene_cases[] = {
    {"pixel scene 3D", "pixel", TEXTURE_PIXELS, make_scene_pixels, 1, 0, 0},
    {"pixel scene 2D", "pixel", TEXTURE_PIXELS, make_scene_pixels, 0, 0, 0},
    {"scene 3D", "scene", 1, make_3d, 0, 0, 0},
    {"scene 2D", "scene", 1, make_2d, 0, 0, 0},
    {.make = 0},
};
