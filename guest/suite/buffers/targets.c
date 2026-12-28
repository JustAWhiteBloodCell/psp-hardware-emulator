#include "targets.h"

enum { COLOR_BYTES = STRIDE * SIZE * 4, DEPTH_BYTES = STRIDE * SIZE * 2, DEPTHS = 0x80000 };
enum { WITHOUT_CACHE = 0x40000000, MEMORY = 0x04000000, LOG_SIZE = 6, REPLACE = 3 };

void *color_address(int number)
{
	return (void *)(MEMORY + number * COLOR_BYTES);
}

volatile u32 *colors(int number)
{
	return (volatile u32 *)((u32)color_address(number) | WITHOUT_CACHE);
}

volatile u16 *depths(int number)
{
	return (volatile u16 *)((MEMORY + DEPTHS + number * DEPTH_BYTES) | WITHOUT_CACHE);
}

void use_colors(int number, enum target_format format, int stride)
{
	command_address(COLOR_BUFFER, COLOR_STRIDE, color_address(number), stride);
	command(PIXEL_FORMAT, format);
}

void use_depths(int number)
{
	command_address(DEPTH_BUFFER, DEPTH_STRIDE, (void *)(MEMORY + DEPTHS + number * DEPTH_BYTES),
	                STRIDE);
}

void begin_target(int color, int depth)
{
	begin();
	use_colors(color, FORMAT_8888, STRIDE);
	use_depths(depth);
}

u32 tile_color(int set, int x, int y)
{
	int number = y / TILE * TILES + x / TILE;

	return ((number + 1) * 0x0B0704u + set * 0x301020u) & COLOR_BITS;
}

void draw_tiles(int set)
{
	for (int y = 0; y < SIZE; y += TILE)
		for (int x = 0; x < SIZE; x += TILE)
			rectangle(x, y, x + TILE, y + TILE, tile_color(set, x, y), NEW_DEPTH);
}

u32 count_tiles(int number, int set)
{
	u32 count = 0;

	for (int y = 0; y < SIZE; y++)
		for (int x = 0; x < SIZE; x++)
			count += (colors(number)[y * STRIDE + x] & COLOR_BITS) == tile_color(set, x, y);
	return count;
}

u32 count_part(int number, int left, int top, int right, int bottom, u32 color)
{
	u32 count = 0;

	for (int y = top; y < bottom; y++)
		for (int x = left; x < right; x++)
			count += (colors(number)[y * STRIDE + x] & COLOR_BITS) == color;
	return count;
}

u32 count_color(int number, u32 color)
{
	return count_part(number, 0, 0, SIZE, SIZE, color);
}

void draw_as_texture(int number, int stride, int is_swizzled)
{
	const struct vertex corners[] = {
		{0, 0, 0, 0, 0, NEW_DEPTH, 0},
		{SIZE, SIZE, 0, SIZE, SIZE, NEW_DEPTH, 0},
	};

	command(TEXTURE, 1);
	command_address(TEXTURE_ADDRESS, TEXTURE_STRIDE, color_address(number), stride);
	command(TEXTURE_MODE, is_swizzled);
	command(TEXTURE_SIZE, LOG_SIZE << 8 | LOG_SIZE);
	command(TEXTURE_FORMAT, FORMAT_8888);
	command(TEXTURE_EFFECT, REPLACE);
	command(TEXTURE_CLEAR_CACHE, 0);
	draw(RECTANGLES, TYPE_SCREEN, corners, 2);
	command(TEXTURE, 0);
}

void draw_buffer(int number)
{
	draw_as_texture(number, STRIDE, 0);
}

/* Only the clear mode writes alpha from the color of a shape. */
void rectangle_with_alpha(int left, int top, int right, int bottom, u32 value)
{
	command(CLEAR_MODE, 0x301);
	rectangle(left, top, right, bottom, value, 0);
	command(CLEAR_MODE, 0);
}

void draw_word(int x, int y, u32 value)
{
	rectangle_with_alpha(x, y, x + 1, y + 1, value);
}
