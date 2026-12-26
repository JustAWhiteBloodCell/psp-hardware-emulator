#include "figure.h"

void begin_figure(void)
{
	begin();
	clear(OLD);
	set_model(0);
}

void command_vector(enum command number, float x, float y, float z)
{
	command_float(number, x);
	command_float(number + 1, y);
	command_float(number + 2, z);
}

void set_light(float x, float y, float z)
{
	static const u8 zeros[] = {
		VERTEX_COLORS, EMISSIVE, AMBIENT, SPECULAR, AMBIENT_LIGHT, SEPARATE_SPECULAR,
		LIGHT_TYPE, LIGHT_AMBIENT, LIGHT_SPECULAR, LIGHT_0 + 1, LIGHT_0 + 2, LIGHT_0 + 3,
	};

	for (unsigned i = 0; i < sizeof zeros; i++)
		command(zeros[i], 0);
	command(LIGHTING, 1);
	command(LIGHT_0, 1);
	command(DIFFUSE, WHITE);
	command(LIGHT_DIFFUSE, WHITE);
	command_vector(POSITION, x, y, z);
}

void draw_figure(enum command number, u32 argument, u32 type, const void *vertices)
{
	command(VERTEX_TYPE, type);
	go(VERTEX_ADDRESS, vertices);
	command(number, argument);
	run();
}

u32 count_correct(u32 color, int left, int top, int right, int bottom)
{
	u32 count = 0;

	for (int y = 0; y < SIZE; y++)
		for (int x = 0; x < SIZE; x++) {
			int is_inside = x >= left && x < right && y >= top && y < bottom;

			count += pixel(x, y) == (is_inside ? color : OLD);
		}
	return count;
}
