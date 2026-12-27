/* Groups B and C: vertices without a pixel. All corners of the shapes are at one location. */
#include "cases.h"
#include "list.h"
#include "vertices.h"

static const struct corner center = {360, 68, 0.5f, 128, 128};

static void put_strip(uint32_t type, int in_graphics_memory)
{
    vertices_begin(type, in_graphics_memory);
    for (uint32_t i = 0; i < VERTICES_IN_CALL; i++)
        vertex(center);
    work_begin();
    if (type & INDEX(FLOAT))
        draw_indexes(TRIANGLE_STRIP, VERTICES_IN_CALL);
    else
        draw_vertices(TRIANGLE_STRIP, VERTICES_IN_CALL);
    work_end();
}

void make_vertices(uint32_t type, uint32_t in_graphics_memory)
{
    put_strip(type, in_graphics_memory);
}

void put_lights(uint32_t lights, uint32_t kind)
{
    command(LIGHTING, 1);
    for (uint32_t i = 0; i < lights; i++) {
        command(LIGHT + i, 1);
        command(LIGHT_TYPE + i, kind);
        command_vector(LIGHT_POSITION + 3 * i, 0.25f * i, 1, 2);
        command_vector(LIGHT_DIRECTION + 3 * i, 0, 0, -1);
        command_vector(LIGHT_ATTENUATION + 3 * i, 1, 0.5f, 0.25f);
        command_float(LIGHT_EXPONENT + i, 4);
        command_float(LIGHT_LIMIT + i, 0.5f);
        for (uint32_t part = 0; part < 3; part++)
            command(LIGHT_COLORS + 3 * i + part, 0x404040);
    }
}

static void make_light(uint32_t lights, uint32_t kind)
{
    put_lights(lights, kind);
    put_strip(NORMAL(FLOAT) | TYPE_FLOAT, 0);
}

static void make_bones(uint32_t count, uint32_t unused)
{
    (void)unused;
    for (uint32_t bone = 0; bone < 8; bone++)
        command_matrix(BONE_SELECT, 12 * bone, 3);
    put_strip(WEIGHTS(FLOAT, count) | TYPE_FLOAT, 0);
}

static void make_morph(uint32_t count, uint32_t unused)
{
    (void)unused;
    for (uint32_t i = 0; i < count; i++)
        command_float(MORPH_WEIGHT + i, 1.0f / count);
    put_strip(MORPH(count) | TYPE_FLOAT, 0);
}

/* The same work for the vertices as the scene with lights. */
static void make_scene_vertices(uint32_t lights, uint32_t kind)
{
    put_lights(lights, kind);
    put_strip(TYPE_SCENE, 0);
}

/* Group K: the vertices have much work, and the size of the triangles changes. */
void make_lit_sides(uint32_t lights, uint32_t side)
{
    put_lights(lights, 1);
    make_sides(side, NORMAL(FLOAT) | TYPE_FLOAT);
}

#define ONE(name, type) {name, "vertex", VERTICES_IN_CALL, make_vertices, type, 0, 0}
#define LIT(name, count, kind) {name, "vertex", VERTICES_IN_CALL, make_light, count, kind, 0}
#define WITH(name, make, count) {name, "vertex", VERTICES_IN_CALL, make, count, 0, 0}

const struct measured_case vertex_cases[] = {
    ONE("vertex float", TYPE_FLOAT),
    ONE("vertex 16 bits", POSITION(BITS_16)),
    ONE("vertex 8 bits", POSITION(BITS_8)),
    ONE("vertex and color", COLOR | TYPE_FLOAT),
    ONE("vertex and texture", COORDINATES(FLOAT) | TYPE_FLOAT),
    ONE("vertex and normal", NORMAL(FLOAT) | TYPE_FLOAT),
    ONE("vertex with all", COLOR | TYPE_SCENE),
    ONE("vertex on screen", TYPE_SCREEN),
    ONE("index 8 bits", INDEX(BITS_8) | TYPE_FLOAT),
    ONE("index 16 bits", INDEX(BITS_16) | TYPE_FLOAT),
    {"vertex in VRAM", "vertex", VERTICES_IN_CALL, make_vertices, TYPE_FLOAT, 1, 0},
    {.make = 0},
};

const struct measured_case light_cases[] = {
    LIT("1 light", 1, 0),
    LIT("2 lights", 2, 0),
    LIT("3 lights", 3, 0),
    LIT("4 lights", 4, 0),
    LIT("1 light, specular", 1, 1),
    LIT("1 point light", 1, 0x100),
    LIT("1 spot light", 1, 0x200),
    WITH("1 bone", make_bones, 1),
    WITH("2 bones", make_bones, 2),
    WITH("4 bones", make_bones, 4),
    WITH("8 bones", make_bones, 8),
    WITH("2 morph vertices", make_morph, 2),
    {"vertex scene", "vertex", VERTICES_IN_CALL, make_scene_vertices, 1, 0, 0},
    {.make = 0},
};
