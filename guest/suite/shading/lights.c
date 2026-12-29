/* Four different lights together. See docs/hardware/graphics-engine.md#light */
#include "../common/report.h"
#include "areas.h"
#include "scene.h"

enum { LIGHTS = 4, COLORS = 3 };

/* Each light has one ambient or diffuse color. The strength is the expected one. */
struct lamp {
	int type;
	enum command color_command;
	u32 color;
	float position[3], direction[3], attenuation, exponent;
	int strength;
};

/* The point light and the spot light are directly in front of the last corner. */
static const struct lamp lamps[LIGHTS] = {
	{DIRECTIONAL, LIGHT_DIFFUSE, 0x102840, {0, 0, 8}, {0, 0, 1}, 1, 0, FULL},
	{DIRECTIONAL, LIGHT_DIFFUSE, 0x402010, {0, 3, 4}, {0, 0, 1}, 1, 0, FULL * 4 / 5},
	{POINT, LIGHT_AMBIENT, 0x305020, {0.5f, -0.5f, 1}, {0, 0, 1}, 2, 0, FULL / 2},
	{SPOT, LIGHT_AMBIENT, 0x503828, {0.5f, -0.5f, 1}, {0, 3, 4}, 1, 1, FULL * 4 / 5},
};

static void put_lamp(int light, const struct lamp *lamp, int is_on)
{
	int vector = 3 * light;

	command(LIGHT_0 + light, is_on);
	command(LIGHT_TYPE + light, lamp->type);
	command_vector(POSITION + vector, lamp->position[0], lamp->position[1], lamp->position[2]);
	command_vector(DIRECTION + vector, lamp->direction[0], lamp->direction[1], lamp->direction[2]);
	command_vector(ATTENUATION + vector, lamp->attenuation, 0, 0);
	command_float(EXPONENT + light, lamp->exponent);
	command_float(LIMIT + light, 0);
	for (int color = 0; color < COLORS; color++)
		command(LIGHT_AMBIENT + vector + color, 0);
	command(lamp->color_command + vector, lamp->color);
}

/* Each bit of `on` is the switch of one light. */
static void examine_together(const char *name, unsigned on)
{
	u32 expected = GLOW;

	begin_light(DIRECTIONAL);
	command(AMBIENT, MATERIAL);
	command(DIFFUSE, MATERIAL);
	for (int light = 0; light < LIGHTS; light++) {
		int is_on = on >> light & 1;

		put_lamp(light, &lamps[light], is_on);
		if (is_on)
			expected = add_colors(expected, part(MATERIAL, lamps[light].color, lamps[light].strength));
	}
	check(name, expected, draw_lit());
}

/* Two equal lights. The sum of one color is more than 255. */
static void examine_limit(void)
{
	static const struct lamp bright = {
		DIRECTIONAL, LIGHT_DIFFUSE, 0x3050A0, {0, 0, 8}, {0, 0, 1}, 1, 0, FULL,
	};
	u32 one = part(MATERIAL, bright.color, FULL);

	begin_light(DIRECTIONAL);
	command(DIFFUSE, MATERIAL);
	put_lamp(0, &bright, 1);
	put_lamp(1, &bright, 1);
	check("lights-limit", add_colors(add_colors(GLOW, one), one), draw_lit());
}

void examine_lights(void)
{
	examine_together("lights-four", 0xF);
	examine_together("lights-second-and-fourth", 0xA);
	examine_limit();
}
