/* See docs/hardware/graphics-engine.md#texture-levels */
#include "../common/report.h"
#include "areas.h"
#include "picture.h"

/* The filter for a smaller picture. */
enum { LINEAR = 1, MIX_LEVELS = 2, USE_LEVELS = 4, LINEAR_LARGER = 1 << 8 };
enum { AUTOMATIC, CONSTANT, SLOPE };
enum { LEVELS = 3, LAST = LEVELS - 1, POWER = 4, SIDE = 1 << POWER, ONE_LEVEL = 16 };
enum { PALETTE_FOR_EACH_LEVEL = 1 << 8, COLORS = 16, INDEX = 1, INDEX_STRIDE = 32 };

static u32 texels[LEVELS][SIDE * SIDE] __attribute__((aligned(16)));
static u8 indices[INDEX_STRIDE / 2 * SIDE] __attribute__((aligned(16)));
static u32 palette[LEVELS * COLORS + COLORS] __attribute__((aligned(64)));

static const u32 colors[LEVELS] = {0x2040C0, 0x80A010, 0xF06070};

/* Level n has 16 >> n texels in each direction. */
static void begin_levels(int filter, int last, int mode, int bias)
{
	begin_picture(FORMAT_8888);
	for (int i = 0; i < LEVELS; i++)
		set_level(i, texels[i], SIDE >> i, POWER - i, POWER - i);
	command(TEXTURE_FILTER, filter);
	command(TEXTURE_MODE, last << 16);
	command(TEXTURE_LEVEL, (bias & 255) << 16 | mode);
}

static u32 draw_constant(int filter, int last, int bias)
{
	begin_levels(filter, last, CONSTANT, bias);
	draw_picture(SIDE, SIDE);
	return pixel(5, 6);
}

static void examine_constant(void)
{
	check("level-0", colors[0], draw_constant(USE_LEVELS, LAST, 0));
	check("level-1", colors[1], draw_constant(USE_LEVELS, LAST, ONE_LEVEL));
	check("level-2", colors[2], draw_constant(USE_LEVELS, LAST, 2 * ONE_LEVEL));
	check("level-below-half", colors[1], draw_constant(USE_LEVELS, LAST, ONE_LEVEL + 7));
	check("level-half", colors[2], draw_constant(USE_LEVELS, LAST, ONE_LEVEL + 8));
	check("level-negative", colors[0], draw_constant(USE_LEVELS, LAST, -ONE_LEVEL));
	check("level-limit", colors[1], draw_constant(USE_LEVELS, 1, 4 * ONE_LEVEL));
	check("level-off", colors[0], draw_constant(0, LAST, ONE_LEVEL));
}

static void examine_mixed_levels(void)
{
	for (int amount = 4; amount <= 8; amount += 4)
		check(amount == 4 ? "level-mix-quarter" : "level-mix-half",
		      mix(colors[1], colors[2], amount, ONE_LEVEL),
		      draw_constant(USE_LEVELS | MIX_LEVELS, LAST, ONE_LEVEL + amount));
}

static u32 draw_automatic(int pixels, int bias)
{
	begin_levels(USE_LEVELS, LAST, AUTOMATIC, bias);
	draw_picture(SIDE, pixels);
	return pixel(1, 2);
}

static void examine_automatic(void)
{
	check("level-same-size", colors[0], draw_automatic(SIDE, 0));
	check("level-half-size", colors[1], draw_automatic(SIDE / 2, 0));
	check("level-quarter-size", colors[2], draw_automatic(SIDE / 4, 0));
	check("level-bias", colors[1], draw_automatic(SIDE / 4, -ONE_LEVEL));
}

static u32 draw_slope(float slope, int bias)
{
	begin_levels(USE_LEVELS, LAST, SLOPE, bias);
	command_float(LEVEL_SLOPE, slope);
	draw_picture(SIDE, SIDE);
	return pixel(5, 6);
}

/* A slope of 1 is level 1. */
static void examine_slope(void)
{
	check("level-slope-half", colors[0], draw_slope(0.5f, 0));
	check("level-slope-1", colors[1], draw_slope(1, 0));
	check("level-slope-2", colors[2], draw_slope(2, 0));
	check("level-slope-bias", colors[1], draw_slope(2, -ONE_LEVEL));
}

static u32 texel(int x, int y)
{
	return (x * 0x0F0300u + y * 0x050D11u + 0x020107u) & 0xFFFFFF;
}

/* A texel of level 1 has 2 x 2 pixels if a texel of level 0 has one. */
static void examine_place(void)
{
	u32 count = 0;

	for (int i = 0; i < SIDE * SIDE / 4; i++)
		texels[1][i] = texel(i % (SIDE / 2), i / (SIDE / 2));
	draw_constant(USE_LEVELS, LAST, ONE_LEVEL);
	for (int i = 0; i < SIDE * SIDE; i++)
		count += pixel(i % SIDE, i / SIDE) == texel(i % SIDE / 2, i / SIDE / 2);
	check("level-place", SIDE * SIDE, count);
}

static u32 draw_with_palette(int mode, int level)
{
	begin_picture(INDEX_4);
	for (int i = 0; i < LEVELS; i++)
		set_level(i, indices, INDEX_STRIDE, POWER - i, POWER - i);
	command_address(PALETTE_ADDRESS, PALETTE_HIGH, palette, 0);
	command(PALETTE_FORMAT, 255 << 8 | FORMAT_8888);
	command(PALETTE_LOAD, sizeof palette / 32);
	command(TEXTURE_FILTER, USE_LEVELS);
	command(TEXTURE_MODE, LAST << 16 | mode);
	command(TEXTURE_LEVEL, level * ONE_LEVEL << 16 | CONSTANT);
	draw_picture(SIDE, SIDE);
	return pixel(5, 6);
}

/* All texels have the same index. */
static void examine_palettes(void)
{
	for (unsigned i = 0; i < sizeof indices; i++)
		indices[i] = INDEX << 4 | INDEX;
	for (int i = 0; i < LEVELS; i++)
		palette[i * COLORS + INDEX] = colors[i];
	check("level-one-palette", colors[0], draw_with_palette(0, 2));
	check("level-palettes", colors[2], draw_with_palette(PALETTE_FOR_EACH_LEVEL, 2));
}

void examine_levels(void)
{
	for (int level = 0; level < LEVELS; level++)
		for (int i = 0; i < SIDE * SIDE; i++)
			texels[level][i] = colors[level];
	examine_constant();
	examine_mixed_levels();
	examine_automatic();
	examine_slope();
	examine_place();
	examine_palettes();
}

/* With two texels for each pixel, the center of a pixel is between two texels. */
static u32 expect_nearest(int x, int y)
{
	return texel(2 * x + 1, 2 * y + 1);
}

static u32 expect_linear(int x, int y)
{
	u32 top = mix(texel(2 * x, 2 * y), texel(2 * x + 1, 2 * y), 1, 2);
	u32 bottom = mix(texel(2 * x, 2 * y + 1), texel(2 * x + 1, 2 * y + 1), 1, 2);

	return mix(top, bottom, 1, 2);
}

/* The number of correct pixels, with only level 0. */
static u32 count_smaller(int filter, u32 (*expected)(int x, int y))
{
	u32 count = 0;

	begin_levels(filter, 0, AUTOMATIC, 0);
	draw_picture(SIDE, SIDE / 2);
	for (int i = 0; i < SIDE * SIDE / 4; i++)
		count += pixel(i % (SIDE / 2), i / (SIDE / 2)) == expected(i % (SIDE / 2), i / (SIDE / 2));
	return count;
}

/* The filter for a larger picture must have no effect. */
void examine_smaller_pictures(void)
{
	for (int i = 0; i < SIDE * SIDE; i++)
		texels[0][i] = texel(i % SIDE, i / SIDE);
	check("smaller-nearest", SIDE * SIDE / 4, count_smaller(LINEAR_LARGER, expect_nearest));
	check("smaller-linear", SIDE * SIDE / 4, count_smaller(LINEAR, expect_linear));
}
