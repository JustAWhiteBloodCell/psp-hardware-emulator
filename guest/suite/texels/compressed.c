/* See docs/hardware/graphics-engine.md#compressed-textures */
#include "../common/report.h"
#include "areas.h"
#include "picture.h"

enum { BLOCK = 4, TEXELS = BLOCK * BLOCK, COLUMNS = 4, ROWS = 2, WIDTH = COLUMNS * BLOCK };
enum { SOURCE_ALPHA = 2, FIXED = 10 };

/* Numbers 0 to 3 from left to right. */
#define ALL_NUMBERS 0xE4

struct color_block { u8 lines[BLOCK]; u16 colors[2]; };
struct alpha_block { struct color_block color; u16 alpha[4]; };

static struct color_block blocks[COLUMNS * ROWS] __attribute__((aligned(16)));
static struct alpha_block alpha_blocks[COLUMNS] __attribute__((aligned(16)));

/* 24 of 31 is 192, 12 is 96, and 48 of 63 is 192. All mixtures are exact. */
#define PACK(red, green, blue) ((red) << 11 | (green) << 5 | (blue))
enum { LARGE = PACK(24, 48, 0), SMALL = PACK(12, 0, 24) };
#define LARGE_COLOR 0x00C0C0u
#define SMALL_COLOR 0xC00060u

static struct color_block color_block(u8 numbers, u16 first, u16 second)
{
	return (struct color_block){{numbers, numbers, numbers, numbers}, {first, second}};
}

static void begin_block(enum texture_format format, const void *texels)
{
	begin_picture(format);
	set_level(0, texels, WIDTH, 4, 3);
}

/* Compares the four pixels of the first line. */
static void check_line(const char *name, const u32 *expected)
{
	u32 count = 0;

	for (int x = 0; x < BLOCK; x++)
		count += pixel(x, 0) == expected[x];
	check(name, BLOCK, count);
}

static void examine_colors(void)
{
	static const u32 steps[] = {LARGE_COLOR, SMALL_COLOR, 0x4080A0, 0x804080};
	static const u32 middle[] = {SMALL_COLOR, LARGE_COLOR, 0x606090, 0};
	static const u32 without_last[] = {SMALL_COLOR, LARGE_COLOR, 0x606090, OLD};

	blocks[0] = color_block(ALL_NUMBERS, LARGE, SMALL);
	begin_block(DXT1, blocks);
	draw_picture(BLOCK, BLOCK);
	check_line("dxt1-two-steps", steps);
	blocks[0] = color_block(ALL_NUMBERS, SMALL, LARGE);
	begin_block(DXT1, blocks);
	draw_picture(BLOCK, BLOCK);
	check_line("dxt1-middle", middle);
	/* Only number 3 has the alpha 0. */
	begin_block(DXT1, blocks);
	command(ALPHA_TEST, 1);
	command(ALPHA_COMPARISON, 255 << 16 | GREATER);
	draw_picture(BLOCK, BLOCK);
	check_line("dxt1-alpha", without_last);
}

/* Each block has one color, and the lines of each block have different numbers. */
static void examine_places(void)
{
	u32 count = 0;

	for (int i = 0; i < COLUMNS * ROWS; i++) {
		blocks[i] = color_block(0, PACK(31, i * 4, 0), 0);
		blocks[i].lines[1] = 0x55;
	}
	begin_block(DXT1, blocks);
	draw_picture(2 * BLOCK, 2 * BLOCK);
	for (int i = 0; i < 4 * TEXELS; i++) {
		int x = i % (2 * BLOCK), y = i / (2 * BLOCK);
		int block = y / BLOCK * COLUMNS + x / BLOCK;

		count += pixel(x, y) == (y % BLOCK == 1 ? 0 : block * 16u << 8 | 0xF8);
	}
	check("dxt1-places", 4 * TEXELS, count);
}

/* Red is 0xF8, and the blending multiplies it with the alpha. Thus the pixel shows the alpha. */
static u32 count_alpha(enum texture_format format, const u8 *expected)
{
	u32 count = 0;

	begin_block(format, alpha_blocks);
	command(BLENDING, 1);
	command(BLEND_FUNCTION, FIXED << 4 | SOURCE_ALPHA);
	command(BLEND_TARGET, 0);
	draw_picture(BLOCK, BLOCK);
	for (int i = 0; i < TEXELS; i++) {
		u32 red = (2 * 0xF8 + 1) * (2 * expected[i] + 1) >> 10;

		count += part(pixel(i % BLOCK, i / BLOCK), 0) == red;
	}
	return count;
}

static void examine_dxt3(void)
{
	u8 expected[TEXELS];

	alpha_blocks[0].color = color_block(0, 0xFFFF, 0);
	for (int line = 0; line < BLOCK; line++)
		alpha_blocks[0].alpha[line] = 0x3210 + line * 0x4444;
	for (int i = 0; i < TEXELS; i++)
		expected[i] = i << 4;
	check("dxt3-alpha", TEXELS, count_alpha(DXT3, expected));
	alpha_blocks[0].color = color_block(ALL_NUMBERS, LARGE, SMALL);
	begin_block(DXT3, alpha_blocks);
	draw_picture(BLOCK, BLOCK);
	check("dxt3-color", 0x4080A0, pixel(2, 0));
}

/* The numbers 0 to 7 two times, with 3 bits for each one, and then the two values. */
static void set_steps(u8 first, u8 second)
{
	for (int i = 0; i < 3; i++)
		alpha_blocks[0].alpha[i] = 0;
	for (int bit = 0; bit < 3 * TEXELS; bit++)
		alpha_blocks[0].alpha[bit / 16] |= (bit / 3 >> bit % 3 & 1) << bit % 16;
	alpha_blocks[0].alpha[3] = second << 8 | first;
}

/* The differences are multiples of 7 and of 5, so all steps are exact. */
static void examine_dxt5(void)
{
	static const u8 six[TEXELS] = {
		217, 7, 187, 157, 127, 97, 67, 37, 217, 7, 187, 157, 127, 97, 67, 37,
	};
	static const u8 four[TEXELS] = {
		10, 210, 50, 90, 130, 170, 0, 255, 10, 210, 50, 90, 130, 170, 0, 255,
	};

	alpha_blocks[0].color = color_block(0, 0xFFFF, 0);
	set_steps(217, 7);
	check("dxt5-six-steps", TEXELS, count_alpha(DXT5, six));
	set_steps(10, 210);
	check("dxt5-four-steps", TEXELS, count_alpha(DXT5, four));
}

void examine_compressed_textures(void)
{
	examine_colors();
	examine_places();
	examine_dxt3();
	examine_dxt5();
}
