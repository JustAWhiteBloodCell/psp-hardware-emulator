/* See docs/hardware/graphics-engine.md#texture, #texture-data, #texture-effects and #copy */
#include "../common/report.h"
#include "areas.h"
#include "draw.h"

enum { SIDE = 8, TEXELS = SIDE * SIDE, LEFT = 16, TOP = 24, INDEX_STRIDE = 16 };
enum format { TEXTURE_565 = 0, TEXTURE_8888 = 3, TEXTURE_INDEX4 = 4, TEXTURE_INDEX8 = 5 };
enum effect { MODULATE = 0, REPLACE = 3 };
enum { SWIZZLED = 1, CLAMP_U = 1, NIBBLE_STRIDE = 32 };

#define OLD 0x445566u
#define LIGHT 0x80FF40u
#define ALIGNED __attribute__((aligned(16)))

static u32 texels[TEXELS] ALIGNED;
static u32 swizzled[TEXELS] ALIGNED;
static u16 short_texels[TEXELS] ALIGNED;
static u8 indices[SIDE * INDEX_STRIDE] ALIGNED;

/* 64 different colors, and all bits of a color occur. */
static u32 color(int number)
{
	return (number * 0x0B0704u + 0x030201u) & 0xFFFFFF;
}

static void make_textures(void)
{
	for (int i = 0; i < TEXELS; i++) {
		int x = i % SIDE, y = i / SIDE;

		texels[i] = color(i);
		/* A block has 4 texels of 32 bits in each line, and 8 lines. */
		swizzled[x / 4 * 32 + y * 4 + x % 4] = color(i);
		short_texels[i] = i * 1000 + i;
		indices[y * INDEX_STRIDE + x] = TEXELS - 1 - i;
	}
}

static void begin_texture(enum format format, const void *data, int stride)
{
	begin();
	clear(OLD);
	command(TEXTURE, 1);
	command_address(TEXTURE_ADDRESS, TEXTURE_STRIDE, data, stride);
	command(TEXTURE_SIZE, 3 << 8 | 3);
	command(TEXTURE_FORMAT, format);
	command(TEXTURE_EFFECT, REPLACE);
	command(TEXTURE_CLEAR_CACHE, 0);
}

static void load_palette(int colors)
{
	command_address(PALETTE_ADDRESS, PALETTE_HIGH, texels, 0);
	command(PALETTE_FORMAT, 0xFF << 8 | TEXTURE_8888);
	command(PALETTE_LOAD, colors / 8);
}

/* The rectangle starts at the texel `u`, and has the size of the texture. */
static void draw_texture(int u)
{
	const struct vertex corners[] = {
		{u, 0, 0, LEFT, TOP, NEW_DEPTH, 0},
		{u + SIDE, SIDE, LIGHT, LEFT + SIDE, TOP + SIDE, NEW_DEPTH, 0},
	};

	draw(RECTANGLES, TYPE_SCREEN, corners, 2);
	run();
}

/* Counts the pixels that have the correct color. */
static u32 count_correct(u32 (*expected)(int number))
{
	u32 count = 0;

	for (int i = 0; i < TEXELS; i++)
		count += pixel(LEFT + i % SIDE, TOP + i / SIDE) == expected(i);
	return count;
}

static u32 expect_modulated(int number)
{
	u32 result = 0;

	for (int shift = 0; shift < 24; shift += 8)
		result |= ((LIGHT >> shift & 255) + 1) * (color(number) >> shift & 255) / 256 << shift;
	return result;
}

/* The GE repeats the high bits of a color with 5 or 6 bits. */
static u32 expect_short(int number)
{
	u32 texel = short_texels[number];
	u32 red = texel & 31, green = texel >> 5 & 63, blue = texel >> 11;

	return (blue << 3 | blue >> 2) << 16 | (green << 2 | green >> 4) << 8 | (red << 3 | red >> 2);
}

static u32 expect_reversed(int number)
{
	return color(TEXELS - 1 - number);
}

/* An index of 4 bits has the left texel in the low bits. */
static u32 expect_nibble(int number)
{
	int x = number % SIDE, byte = indices[number / SIDE * INDEX_STRIDE + x / 2];

	return color(x % 2 ? byte >> 4 : byte & 15);
}

static u32 expect_last_column(int number)
{
	return color(number / SIDE * SIDE + SIDE - 1);
}

static void examine_formats(void)
{
	begin_texture(TEXTURE_8888, texels, SIDE);
	draw_texture(0);
	check("texture-8888", TEXELS, count_correct(color));
	check("texture-size", SIZE * SIZE - TEXELS, count_pixels(OLD));
	begin_texture(TEXTURE_565, short_texels, SIDE);
	draw_texture(0);
	check("texture-565", TEXELS, count_correct(expect_short));
	begin_texture(TEXTURE_INDEX8, indices, INDEX_STRIDE);
	load_palette(TEXELS);
	draw_texture(0);
	check("texture-index8", TEXELS, count_correct(expect_reversed));
	begin_texture(TEXTURE_INDEX4, indices, NIBBLE_STRIDE);
	load_palette(16);
	draw_texture(0);
	check("texture-index4", TEXELS, count_correct(expect_nibble));
	begin_texture(TEXTURE_8888, swizzled, SIDE);
	command(TEXTURE_MODE, SWIZZLED);
	draw_texture(0);
	check("texture-swizzled", TEXELS, count_correct(color));
}

static void examine_use(void)
{
	begin_texture(TEXTURE_8888, texels, SIDE);
	command(TEXTURE_EFFECT, MODULATE);
	draw_texture(0);
	check("texture-modulate", TEXELS, count_correct(expect_modulated));
	begin_texture(TEXTURE_8888, texels, SIDE);
	draw_texture(SIDE);
	check("texture-repeat", TEXELS, count_correct(color));
	begin_texture(TEXTURE_8888, texels, SIDE);
	command(TEXTURE_CLAMP, CLAMP_U);
	draw_texture(SIDE);
	check("texture-clamp", TEXELS, count_correct(expect_last_column));
}

static void examine_copy(void)
{
	begin();
	clear(OLD);
	command_address(COPY_SOURCE, COPY_SOURCE_STRIDE, texels, SIDE);
	command_address(COPY_TARGET, COPY_TARGET_STRIDE, (void *)0x04000000, SIZE);
	command(COPY_SOURCE_PLACE, 0);
	command(COPY_TARGET_PLACE, TOP << 10 | LEFT);
	command(COPY_SIZE, (SIDE - 1) << 10 | (SIDE - 1));
	command(COPY_START, 1);
	run();
	check("copy", TEXELS, count_correct(color));
	check("copy-size", SIZE * SIZE - TEXELS, count_pixels(OLD));
}

void examine_textures(void)
{
	make_textures();
	examine_formats();
	examine_use();
	examine_copy();
}
