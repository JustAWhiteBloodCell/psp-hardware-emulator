/* See docs/hardware/graphics-engine.md#light */
#include "../common/report.h"
#include "../graphics/draw.h"
#include "areas.h"
#include "model_vertex.h"

enum { DIRECTIONAL = 0 << 8, POINT = 1 << 8, SPOT = 2 << 8, WITH_SPECULAR = 1 };
enum { FULL = 256, MATERIAL_AMBIENT = 1, MATERIAL_DIFFUSE = 2 };

#define OLD 0x112233u
#define GLOW 0x102030u
#define MATERIAL 0x80C0FFu
#define LAMP 0xF06428u
#define VERTEX_COLOR 0x3060C0u

static struct model_vertex corners[2] __attribute__((aligned(16)));

/* The product of two colors and one strength, for each of the three colors. */
static u32 lit(u32 material, u32 lamp, int strength)
{
	u32 result = 0;

	for (int shift = 0; shift < 24; shift += 8) {
		u32 part = (2 * (material >> shift & 255) + 1) * (2 * (lamp >> shift & 255) + 1) >> 10;
		u32 sum = ((2 * part + 1) * (2 * strength + 1) >> 10) + (GLOW >> shift & 255);

		result |= (sum > 255 ? 255 : sum) << shift;
	}
	return result;
}

static void command_vector(enum command number, float x, float y, float z)
{
	command_float(number, x);
	command_float(number + 1, y);
	command_float(number + 2, z);
}

/* All colors are black, except the one of the emission. The light has no attenuation. */
static void begin_light(int type)
{
	static const u8 black[] = {
		VERTEX_COLORS, AMBIENT, DIFFUSE, SPECULAR, AMBIENT_LIGHT, SEPARATE_SPECULAR,
		LIGHT_AMBIENT, LIGHT_DIFFUSE, LIGHT_SPECULAR, LIGHT_0 + 1, LIGHT_0 + 2, LIGHT_0 + 3,
	};

	begin();
	clear(OLD);
	set_model(0);
	for (unsigned i = 0; i < sizeof black; i++)
		command(black[i], 0);
	command(LIGHTING, 1);
	command(LIGHT_0, 1);
	command(LIGHT_TYPE, type);
	command(EMISSIVE, GLOW);
	command_float(SPECULAR_POWER, 1);
	command_vector(POSITION, 0, 0, 1);
	command_vector(DIRECTION, 0, 0, 1);
	command_vector(ATTENUATION, 1, 0, 0);
	command_float(EXPONENT, 0);
	command_float(LIMIT, 0);
}

/* The normal goes to the viewer. */
static u32 draw_lit(void)
{
	for (int i = 0; i < 2; i++)
		corners[i] = (struct model_vertex){
			VERTEX_COLOR, {0, 0, ONE}, {i ? HALF : -HALF, i ? -HALF : HALF, 0},
		};
	command(VERTEX_TYPE, TYPE_NORMAL);
	go(VERTEX_ADDRESS, corners);
	command(DRAW, RECTANGLES << 16 | 2);
	run();
	return pixel(SIZE / 2, SIZE / 2);
}

static void examine_ambient(void)
{
	begin_light(DIRECTIONAL);
	command(LIGHT_0, 0);
	check("light-emissive", GLOW, draw_lit());
	begin_light(DIRECTIONAL);
	command(AMBIENT, MATERIAL);
	command(AMBIENT_LIGHT, LAMP);
	check("light-ambient", lit(MATERIAL, LAMP, FULL), draw_lit());
	/* No light is on, so only the ambient light of the scene has an effect. */
	begin_light(DIRECTIONAL);
	command(LIGHT_0, 0);
	command(AMBIENT, MATERIAL);
	command(AMBIENT_LIGHT, LAMP);
	command(VERTEX_COLORS, MATERIAL_AMBIENT);
	check("light-vertex-ambient", lit(VERTEX_COLOR, LAMP, FULL), draw_lit());
}

static void begin_diffuse(float x, float y, float z)
{
	begin_light(DIRECTIONAL);
	command(DIFFUSE, MATERIAL);
	command(LIGHT_DIFFUSE, LAMP);
	command_vector(POSITION, x, y, z);
}

static void examine_diffuse(void)
{
	begin_diffuse(0, 0, 8);
	check("light-diffuse", lit(MATERIAL, LAMP, FULL), draw_lit());
	begin_diffuse(0, 0, -8);
	check("light-behind", GLOW, draw_lit());
	/* The angle has the cosine 0.8. */
	begin_diffuse(0, 3, 4);
	check("light-angle", lit(MATERIAL, LAMP, FULL * 4 / 5), draw_lit());
	begin_diffuse(0, 0, 8);
	command(VERTEX_COLORS, MATERIAL_DIFFUSE);
	check("light-vertex-color", lit(VERTEX_COLOR, LAMP, FULL), draw_lit());
}

/* With the light and the viewer in the direction of the normal, the strength is 1. */
static void examine_specular(void)
{
	begin_light(DIRECTIONAL | WITH_SPECULAR);
	command(SPECULAR, MATERIAL);
	command(LIGHT_SPECULAR, LAMP);
	check("light-specular", lit(MATERIAL, LAMP, FULL), draw_lit());
	begin_light(DIRECTIONAL);
	command(SPECULAR, MATERIAL);
	command(LIGHT_SPECULAR, LAMP);
	check("light-no-specular", GLOW, draw_lit());
}

/* The ambient part of a light has no angle, so it shows only the distance and the spot. */
static void begin_near_light(int type)
{
	begin_light(type);
	command(AMBIENT, MATERIAL);
	command(LIGHT_AMBIENT, LAMP);
}

static void examine_distance_and_spot(void)
{
	begin_near_light(POINT);
	command_vector(ATTENUATION, 2, 0, 0);
	check("light-distance", lit(MATERIAL, LAMP, FULL / 2), draw_lit());
	begin_near_light(SPOT);
	command_vector(POSITION, 0, 0, 64);
	command_float(LIMIT, 0.5f);
	check("light-spot", lit(MATERIAL, LAMP, FULL), draw_lit());
	begin_near_light(SPOT);
	command_vector(POSITION, 0, 0, 64);
	command_vector(DIRECTION, 1, 0, 0);
	command_float(LIMIT, 0.5f);
	check("light-outside-spot", GLOW, draw_lit());
}

void examine_light(void)
{
	examine_ambient();
	examine_diffuse();
	examine_specular();
	examine_distance_and_spot();
}
