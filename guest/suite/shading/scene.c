#include "scene.h"

static struct model_vertex corners[2] __attribute__((aligned(16)));

u32 part(u32 material, u32 lamp, int strength)
{
	u32 result = 0;

	for (int shift = 0; shift < 24; shift += 8) {
		u32 color = (2 * (material >> shift & 255) + 1) * (2 * (lamp >> shift & 255) + 1) >> 10;

		result |= ((2 * color + 1) * (2 * strength + 1) >> 10) << shift;
	}
	return result;
}

u32 add_colors(u32 first, u32 second)
{
	u32 result = 0;

	for (int shift = 0; shift < 24; shift += 8) {
		u32 sum = (first >> shift & 255) + (second >> shift & 255);

		result |= (sum > 255 ? 255 : sum) << shift;
	}
	return result;
}

u32 lit(u32 material, u32 lamp, int strength)
{
	return add_colors(GLOW, part(material, lamp, strength));
}

void command_vector(enum command number, float x, float y, float z)
{
	command_float(number, x);
	command_float(number + 1, y);
	command_float(number + 2, z);
}

void begin_light(int type)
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

void begin_diffuse(float x, float y, float z)
{
	begin_light(DIRECTIONAL);
	command(DIFFUSE, MATERIAL);
	command(LIGHT_DIFFUSE, LAMP);
	command_vector(POSITION, x, y, z);
}

u32 draw_lit(void)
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
