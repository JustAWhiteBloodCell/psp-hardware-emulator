#include "picture.h"

enum { REPLACE = 3, WITH_ALPHA = 1 << 8 };

void begin_picture(enum texture_format format)
{
	begin();
	clear(OLD);
	command(TEXTURE, 1);
	command(TEXTURE_FORMAT, format);
	command(TEXTURE_EFFECT, REPLACE | WITH_ALPHA);
	command(TEXTURE_CLEAR_CACHE, 0);
}

void set_level(int level, const void *texels, int stride, int width_power, int height_power)
{
	command_address(TEXTURE_ADDRESS + level, TEXTURE_STRIDE + level, texels, stride);
	command(TEXTURE_SIZE + level, height_power << 8 | width_power);
}

void draw_picture(int texels, int pixels)
{
	const struct vertex corners[] = {
		{0, 0, 0, 0, 0, NEW_DEPTH, 0},
		{texels, texels, 0, pixels, pixels, NEW_DEPTH, 0},
	};

	draw(RECTANGLES, TYPE_SCREEN, corners, 2);
	run();
}

u32 mix(u32 first, u32 second, u32 amount, u32 whole)
{
	u32 result = 0;

	for (int i = 0; i < 3; i++)
		result |= (part(first, i) * (whole - amount) + part(second, i) * amount) / whole << i * 8;
	return result;
}
