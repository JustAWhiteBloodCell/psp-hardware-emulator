/* A surface with light 0 and a known material. See docs/hardware/graphics-engine.md#light */
#ifndef SCENE_H
#define SCENE_H

#include "../graphics/draw.h"
#include "model_vertex.h"

enum { DIRECTIONAL = 0 << 8, POINT = 1 << 8, SPOT = 2 << 8, WITH_SPECULAR = 1, WITH_POWER = 2 };
enum { FULL = 256, MATERIAL_AMBIENT = 1, MATERIAL_DIFFUSE = 2 };

#define OLD 0x112233u
#define GLOW 0x102030u
#define MATERIAL 0x80C0FFu
#define LAMP 0xF06428u
#define VERTEX_COLOR 0x3060C0u

/* The product of two colors and one strength, for each of the three colors. */
u32 part(u32 material, u32 lamp, int strength);
/* The sum of each color stays below 256. */
u32 add_colors(u32 first, u32 second);
/* One part of a light, together with the emission. */
u32 lit(u32 material, u32 lamp, int strength);

void command_vector(enum command number, float x, float y, float z);
/* All colors are black, except the one of the emission. The light has no attenuation. */
void begin_light(int type);
void begin_diffuse(float x, float y, float z);
/* Draws a rectangle with its normal to the viewer. Its last corner is at (0.5, -0.5, 0), and the
 * complete rectangle has the light of this corner. */
u32 draw_lit(void);

#endif
