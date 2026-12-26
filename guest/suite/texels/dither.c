/* See docs/hardware/graphics-engine.md#dithering */
#include "../common/report.h"
#include "areas.h"
#include "picture.h"

enum { SIDE = 4, ALL_PIXELS = SIZE * SIZE };

/* The graphics memory without the cache of the CPU, with 16 bits for each pixel. */
#define SHORT_PIXELS ((volatile u16 *)0x44000000)

/* Each number from -8 to 7 is here one time. */
static const s8 matrix[SIDE][SIDE] = {{-8, 0, -6, 2}, {4, -4, 6, -2}, {-5, 3, -7, 1}, {7, -1, 5, -3}};

static void begin_dither(void)
{
	begin();
	clear(OLD);
	command(DITHER, 1);
	for (int line = 0; line < SIDE; line++) {
		u32 values = 0;

		for (int column = 0; column < SIDE; column++)
			values |= (matrix[line][column] & 15) << 4 * column;
		command(DITHER_LINE + line, values);
	}
}

/* One of the three colors of the pixel. */
static u32 dithered(u32 color, int number, int x, int y)
{
	int result = (int)part(color, number) + matrix[y % SIDE][x % SIDE];

	return result < 0 ? 0 : result > 255 ? 255 : result;
}

static u32 count_dithered(u32 color)
{
	u32 count = 0;

	for (int y = 0; y < SIZE; y++)
		for (int x = 0; x < SIZE; x++) {
			u32 expected = 0;

			for (int i = 0; i < 3; i++)
				expected |= dithered(color, i, x, y) << 8 * i;
			count += pixel(x, y) == expected;
		}
	return count;
}

static u32 count_dithered_565(u32 color)
{
	u32 count = 0;

	for (int y = 0; y < SIZE; y++)
		for (int x = 0; x < SIZE; x++) {
			u32 expected = dithered(color, 0, x, y) >> 3 | dithered(color, 1, x, y) >> 2 << 5
			               | dithered(color, 2, x, y) >> 3 << 11;

			count += SHORT_PIXELS[y * SIZE + x] == expected;
		}
	return count;
}

static void draw_dithered(u32 color)
{
	rectangle(0, 0, SIZE, SIZE, color, NEW_DEPTH);
	run();
}

/* 3 is below the largest change, and 0xFC is less than 7 from the limit. */
void examine_dithering(void)
{
	begin_dither();
	draw_dithered(0xC08040);
	check("dither", ALL_PIXELS, count_dithered(0xC08040));
	begin_dither();
	draw_dithered(0x03FC80);
	check("dither-limits", ALL_PIXELS, count_dithered(0x03FC80));
	begin_dither();
	command(PIXEL_FORMAT, FORMAT_565);
	draw_dithered(0xC08040);
	check("dither-565", ALL_PIXELS, count_dithered_565(0xC08040));
	begin_dither();
	clear(0x208060);
	run();
	check("dither-clear", ALL_PIXELS, count_dithered(0x208060));
}
