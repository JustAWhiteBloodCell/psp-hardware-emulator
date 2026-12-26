/* See docs/hardware/graphics-engine.md#morphing */
#include "../common/report.h"
#include "areas.h"
#include "figure.h"

enum { MOST = 8, CORNERS = 2 };

/* Color and position of 16 bits. The number of morph vertices is minus 1. */
#define TYPE(color, count) ((color) << 2 | 2u << 7 | ((count) - 1u) << 18)
enum { RGB565 = 4, RGBA8888 = 7 };

struct wide { u32 color; s16 position[3]; };
struct narrow { u16 color; s16 position[3]; };

static struct wide vertices[(CORNERS + 1) * MOST] __attribute__((aligned(16)));
static struct narrow narrow_vertices[CORNERS * 2] __attribute__((aligned(16)));

/* The two corners of a rectangle in one morph vertex of `count`. */
static void put(int morph, int count, u32 color, int left, int top, int right, int bottom)
{
	vertices[morph] = (struct wide){color, {MODEL_X(left), MODEL_Y(top), 0}};
	vertices[count + morph] = (struct wide){color, {MODEL_X(right), MODEL_Y(bottom), 0}};
}

static void begin_morph(int count, const float *weights)
{
	begin_figure();
	for (int i = 0; i < count; i++)
		command_float(MORPH_WEIGHT + i, weights[i]);
}

static void draw_morph(int count, const float *weights)
{
	begin_morph(count, weights);
	draw_figure(DRAW, RECTANGLES << 16 | CORNERS, TYPE(RGBA8888, count), vertices);
}

static void examine_positions(void)
{
	static const float first[] = {1, 0}, second[] = {0, 1}, middle[] = {0.5f, 0.5f};

	put(0, 2, COLOR, 8, 8, 24, 24);
	put(1, 2, COLOR, 24, 40, 56, 48);
	draw_morph(2, first);
	check("morph-first", ALL_PIXELS, count_correct(COLOR, 8, 8, 24, 24));
	draw_morph(2, second);
	check("morph-second", ALL_PIXELS, count_correct(COLOR, 24, 40, 56, 48));
	draw_morph(2, middle);
	check("morph-middle", ALL_PIXELS, count_correct(COLOR, 16, 24, 40, 36));
}

/* The mean value of 0 to 28 pixels in steps of 4 is 14. */
static void examine_eight(void)
{
	float weights[MOST];

	for (int i = 0; i < MOST; i++) {
		weights[i] = 1.0f / MOST;
		put(i, MOST, COLOR, 4 * i, 8, 32 + 4 * i, 24);
	}
	draw_morph(MOST, weights);
	check("morph-eight", ALL_PIXELS, count_correct(COLOR, 14, 8, 46, 24));
}

/* With one morph vertex, the weight has no effect. An index selects a full group. */
static void examine_groups(void)
{
	static const float quarter[] = {0.25f}, second[] = {0, 1};
	static const u8 indices[] __attribute__((aligned(16))) = {1, 2};

	put(0, 1, COLOR, 8, 8, 24, 24);
	draw_morph(1, quarter);
	check("morph-one", ALL_PIXELS, count_correct(COLOR, 8, 8, 24, 24));

	put(0, 2, WHITE, 8, 8, 16, 16);
	put(1, 2, WHITE, 8, 8, 16, 16);
	vertices[3] = (struct wide){COLOR, {MODEL_X(16), MODEL_Y(20), 0}};
	vertices[5] = (struct wide){COLOR, {MODEL_X(48), MODEL_Y(52), 0}};
	begin_morph(2, second);
	go(INDEX_ADDRESS, indices);
	draw_figure(DRAW, RECTANGLES << 16 | CORNERS, TYPE(RGBA8888, 2) | INDEX_BYTES, vertices);
	check("morph-index", ALL_PIXELS, count_correct(COLOR, 16, 20, 48, 52));
}

static u32 draw_colors(const float *weights, u32 first, u32 second)
{
	put(0, 2, first, 8, 8, 40, 40);
	put(1, 2, second, 8, 8, 40, 40);
	draw_morph(2, weights);
	return pixel(16, 16);
}

/* A color of 16 bits first becomes one of 8 bits, and the GE ignores the fraction of the result. */
static u32 draw_narrow_colors(const float *weights)
{
	for (int i = 0; i < CORNERS * 2; i++) {
		int at = i < 2 ? 8 : 40;

		narrow_vertices[i] = (struct narrow){i % 2 ? 0 : 0xFFFF, {MODEL_X(at), MODEL_Y(at), 0}};
	}
	begin_morph(2, weights);
	draw_figure(DRAW, RECTANGLES << 16 | CORNERS, TYPE(RGB565, 2), narrow_vertices);
	return pixel(16, 16);
}

static void examine_colors(void)
{
	static const float middle[] = {0.5f, 0.5f}, sum[] = {1, 1};

	check("morph-color", 0x605040, draw_colors(middle, 0xA06030, 0x204050));
	check("morph-color-limit", 0xFFFF60, draw_colors(sum, 0xA0FF30, 0x902030));
	check("morph-color-16", 0x7F7F7F, draw_narrow_colors(middle));
}

void examine_morphing(void)
{
	examine_positions();
	examine_eight();
	examine_groups();
	examine_colors();
}
