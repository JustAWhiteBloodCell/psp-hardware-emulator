/* The parts that the owner starts one at a time. */
#include "cases.h"

/* The first estimate: how long do the lists of a game take? */
static const char *const short_names[] = {
    "empty list", "no operation", "call", "vertex float", "vertex with all", "vertex on screen",
    "1 light", "vertex scene", "empty triangles", "side 1", "side 8", "side 32", "flat", "blended",
    "depth passes, writes", "clear all", "8888", "index 8", "index 8 linear", "palette 32",
    "pixel scene 3D", "pixel scene 2D", "scene 3D", "scene 2D", 0,
};

static const char *const clock_names[] = {
    "empty list", "no operation", "vertex float", "4 lights", "side 1", "flat", "blended",
    "index 8 linear", "8888 in RAM", "copy VRAM to VRAM", "copy RAM to VRAM", "scene 3D",
    "scene 2D", 0,
};

const struct part parts[PARTS] = {
    {"short", {0}, short_names, 0},
    {"vertices", {command_cases, vertex_cases, light_cases, shape_cases, 0}, 0, 0},
    {"pixels", {pixel_cases, clear_cases, picture_cases, 0}, 0, 0},
    {"textures", {texture_cases, cache_cases, copy_cases, scene_cases, 0}, 0, 0},
    {"clock", {0}, clock_names, 1},
};
