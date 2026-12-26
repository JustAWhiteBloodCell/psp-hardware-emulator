/* See docs/hardware/graphics-engine.md#bones */
#include "../common/report.h"
#include "areas.h"
#include "figure.h"

enum { MOST = 8, CORNERS = 2, MATRIX = 12, ONE = 0x80, HALF = 0x40, LONGEST = 0x7FFF };

/* Weights of 8 bits, color, normal and position. The number of weights is minus 1. */
#define TYPE(count) (7u << 2 | 2u << 5 | 2u << 7 | 1u << 9 | ((count) - 1u) << 14)
#define TYPE_WITHOUT_WEIGHTS (7u << 2 | 2u << 5 | 2u << 7)
#define TWO_MORPHS (1u << 18)

struct part { u32 color; s16 normal[3], position[3]; };
/* The color starts after the first multiple of 4 bytes. */
struct four { u8 weights[4]; struct part part; };
struct eight { u8 weights[MOST]; struct part part; };

static struct four vertices[CORNERS * 2] __attribute__((aligned(16)));
static struct eight long_vertices[CORNERS] __attribute__((aligned(16)));
static struct part parts[CORNERS] __attribute__((aligned(16)));

/* The rectangle from 24 to 40 in X and Y. */
static struct part corner(int is_last)
{
	int at = is_last ? 40 : 24;

	return (struct part){COLOR, {0, 0, LONGEST}, {MODEL_X(at), MODEL_Y(at), 0}};
}

/* The matrix has the three columns, and it moves X by a number of pixels. */
static void set_bone(int bone, const float *columns, int pixels)
{
	command(BONE_SELECT, bone * MATRIX);
	for (int i = 0; i < 9; i++)
		command_float(BONE_VALUE, columns[i]);
	command_float(BONE_VALUE, pixels / (SIZE / 2.0f));
	command_float(BONE_VALUE, 0);
	command_float(BONE_VALUE, 0);
}

/* Each bone moves the figure to a different place. */
static void begin_bones(void)
{
	static const float same[] = {1, 0, 0, 0, 1, 0, 0, 0, 1};
	static const s8 moves[MOST] = {0, 16, -16, 8, 12, 20, 4, -20};

	begin_figure();
	for (int i = 0; i < MOST; i++)
		set_bone(i, same, moves[i]);
}

static void put_weights(u8 first, u8 second, u8 third)
{
	for (int i = 0; i < CORNERS; i++)
		vertices[i] = (struct four){{first, second, third, 0}, corner(i)};
}

static void draw_bones(int count)
{
	draw_figure(DRAW, RECTANGLES << 16 | CORNERS, TYPE(count), vertices);
}

static void examine_moves(void)
{
	begin_bones();
	put_weights(0, ONE, 0);
	draw_bones(2);
	check("bone-second", ALL_PIXELS, count_correct(COLOR, 40, 24, 56, 40));
	begin_bones();
	put_weights(0, 0, ONE);
	draw_bones(3);
	check("bone-third", ALL_PIXELS, count_correct(COLOR, 8, 24, 24, 40));
	begin_bones();
	put_weights(HALF, HALF, 0);
	draw_bones(2);
	check("bone-two", ALL_PIXELS, count_correct(COLOR, 32, 24, 48, 40));
	/* The sum of the weights is 2, so the figure has the double size, and the move stays 16. */
	begin_bones();
	put_weights(ONE, ONE, 0);
	draw_bones(2);
	check("bone-sum", ALL_PIXELS, count_correct(COLOR, 32, 16, 64, 48));
}

static void examine_number_of_bones(void)
{
	for (int i = 0; i < CORNERS; i++)
		long_vertices[i] = (struct eight){{[MOST - 1] = ONE}, corner(i)};
	begin_bones();
	draw_figure(DRAW, RECTANGLES << 16 | CORNERS, TYPE(MOST), long_vertices);
	check("bone-eighth", ALL_PIXELS, count_correct(COLOR, 4, 24, 20, 40));

	/* The bones 1 and 6 move the figure by 16 and by 4, so the result is 10. The last byte is
	 * not a weight, and it must have no effect. */
	for (int i = 0; i < CORNERS; i++)
		long_vertices[i] = (struct eight){{0, HALF, 0, 0, 0, 0, HALF, ONE}, corner(i)};
	begin_bones();
	draw_figure(DRAW, RECTANGLES << 16 | CORNERS, TYPE(MOST - 1), long_vertices);
	check("bone-seven", ALL_PIXELS, count_correct(COLOR, 34, 24, 50, 40));

	for (int i = 0; i < CORNERS; i++)
		parts[i] = corner(i);
	begin_bones();
	draw_figure(DRAW, RECTANGLES << 16 | CORNERS, TYPE_WITHOUT_WEIGHTS, parts);
	check("bone-none", ALL_PIXELS, count_correct(COLOR, 24, 24, 40, 40));
}

/* The third column of the bone is X, so it turns the normal from Z to X. Z of the position is 0, so
 * the figure does not move. */
static u32 draw_turned(float x, float z)
{
	static const float turned[] = {1, 0, 0, 0, 1, 0, 1, 0, 0};

	begin_figure();
	set_bone(0, turned, 0);
	set_light(x, 0, z);
	put_weights(ONE, 0, 0);
	draw_bones(1);
	return pixel(SIZE / 2, SIZE / 2);
}

static void examine_normals(void)
{
	check("bone-normal", WHITE, draw_turned(1, 0));
	check("bone-old-normal", 0, draw_turned(0, 1));
}

/* Two sources give different rules. With mixed weights the figure moves by 8, and with those of
 * the first morph vertex it does not move. */
static void measure_morph_weights(void)
{
	begin_bones();
	for (int i = 0; i < CORNERS * 2; i++) {
		u8 second = i % 2 ? ONE : 0;

		vertices[i] = (struct four){{ONE - second, second, 0, 0}, corner(i / 2)};
	}
	command_float(MORPH_WEIGHT, 0.5f);
	command_float(MORPH_WEIGHT + 1, 0.5f);
	draw_figure(DRAW, RECTANGLES << 16 | CORNERS, TYPE(2) | TWO_MORPHS, vertices);
	measure("bone-mixed-weights", count_correct(COLOR, 32, 24, 48, 40));
	measure("bone-first-weights", count_correct(COLOR, 24, 24, 40, 40));
}

void examine_bones(void)
{
	examine_moves();
	examine_number_of_bones();
	examine_normals();
	measure_morph_weights();
}
