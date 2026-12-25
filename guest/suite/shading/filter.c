/* See docs/hardware/graphics-engine.md#texture-filter */
#include "../common/report.h"
#include "../graphics/draw.h"
#include "areas.h"

enum { SIDE = 8, SCALE = 2, WIDTH = SIDE * SCALE, INNER = WIDTH - 2, PARTS = 16 };
enum { FORMAT_8888 = 3, REPLACE = 3, LINEAR = 1 << 8 };

#define OLD 0x112233u

static u32 texels[SIDE * SIDE] __attribute__((aligned(16)));

static u32 texel(int x, int y)
{
	return (x * 0x1F0300u + y * 0x051D11u + 0x020107u) & 0xFFFFFF;
}

static u32 mix(u32 first, u32 second, u32 part)
{
	u32 result = 0;

	for (int shift = 0; shift < 24; shift += 8)
		result |= ((first >> shift & 255) * (PARTS - part) + (second >> shift & 255) * part) / PARTS
		          << shift;
	return result;
}

/* The distance from the center of the first texel, in 1/16 texel. The center of the pixel is
 * half a pixel from its corner. */
static int place(int at)
{
	return (2 * at + 1) * PARTS / (2 * SCALE) - PARTS / 2;
}

/* The GE mixes the two texels of each line first, and then the two results. */
static u32 expect_linear(int x, int y)
{
	int u = place(x), v = place(y), column = u / PARTS, line = v / PARTS;
	u32 top = mix(texel(column, line), texel(column + 1, line), u % PARTS);
	u32 bottom = mix(texel(column, line + 1), texel(column + 1, line + 1), u % PARTS);

	return mix(top, bottom, v % PARTS);
}

static u32 expect_nearest(int x, int y)
{
	return texel(x / SCALE, y / SCALE);
}

static void draw_larger(u32 filter)
{
	static const struct vertex corners[] = {
		{0, 0, 0, 0, 0, NEW_DEPTH, 0},
		{SIDE, SIDE, 0, WIDTH, WIDTH, NEW_DEPTH, 0},
	};

	begin();
	clear(OLD);
	command(TEXTURE, 1);
	command_address(TEXTURE_ADDRESS, TEXTURE_STRIDE, texels, SIDE);
	command(TEXTURE_SIZE, 3 << 8 | 3);
	command(TEXTURE_FORMAT, FORMAT_8888);
	command(TEXTURE_EFFECT, REPLACE);
	command(TEXTURE_FILTER, filter);
	command(TEXTURE_CLEAR_CACHE, 0);
	draw(RECTANGLES, TYPE_SCREEN, corners, 2);
	run();
}

/* Counts the correct pixels. The pixels at the sides also use texels of the other side. */
static u32 count_correct(u32 (*expected)(int x, int y))
{
	u32 count = 0;

	for (int y = 1; y <= INNER; y++)
		for (int x = 1; x <= INNER; x++)
			count += pixel(x, y) == expected(x, y);
	return count;
}

void examine_filter(void)
{
	for (int i = 0; i < SIDE * SIDE; i++)
		texels[i] = texel(i % SIDE, i / SIDE);
	draw_larger(0);
	check("filter-nearest", INNER * INNER, count_correct(expect_nearest));
	draw_larger(LINEAR);
	check("filter-linear", INNER * INNER, count_correct(expect_linear));
	check("filter-linear-pixel", expect_linear(5, 8), pixel(5, 8));
}
