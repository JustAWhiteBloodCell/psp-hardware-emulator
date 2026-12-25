/* See docs/hardware/graphics-engine.md#shapes and #transformation */
#include "../common/report.h"
#include "areas.h"
#include "draw.h"

#define OLD 0x102030u
#define NEW 0x807060u
#define OTHER 0x00FF00u

enum { HALF = 0x4000, CENTER = 2048 };

/* The four corners of a square with 32 x 32 pixels, in the sequence of a strip. */
static const struct vertex square[] = {
	{0, 0, OTHER, 0, 0, NEW_DEPTH, 0},
	{0, 0, OTHER, 32, 0, NEW_DEPTH, 0},
	{0, 0, NEW, 0, 32, NEW_DEPTH, 0},
	{0, 0, NEW, 32, 32, NEW_DEPTH, 0},
};

static void begin_shape(void)
{
	begin();
	clear(OLD);
}

static void examine_rectangle(void)
{
	begin_shape();
	run();
	check("clear", SIZE * SIZE, count_pixels(OLD));
	begin_shape();
	rectangle(8, 8, 16, 16, NEW, NEW_DEPTH);
	run();
	check("rectangle", 64, count_pixels(NEW));
	check("rectangle-first", NEW, pixel(8, 8));
	check("rectangle-last", NEW, pixel(15, 15));
	begin_shape();
	command(SCISSOR_START, 4 << 10 | 4);
	command(SCISSOR_END, 7 << 10 | 7);
	rectangle(0, 0, SIZE, SIZE, NEW, NEW_DEPTH);
	run();
	check("scissor", 16, count_pixels(NEW));
	check("scissor-last", NEW, pixel(7, 7));
}

/* Without smooth shading, the last vertex gives the color. */
static void examine_triangles(void)
{
	static const u8 indices[] __attribute__((aligned(16))) = {0, 1, 2, 2, 1, 3};
	const struct vertex fan[] = {square[0], square[1], square[3], square[2]};

	begin_shape();
	draw(TRIANGLES, TYPE_SCREEN, square, 3);
	run();
	check("triangle-inside", NEW, pixel(4, 4));
	check("triangle-outside", OLD, pixel(30, 30));
	measure("triangle-pixels", count_pixels(NEW));
	begin_shape();
	draw(TRIANGLE_STRIP, TYPE_SCREEN, square, 4);
	run();
	check("strip", 32 * 32, count_pixels(NEW));
	begin_shape();
	draw(TRIANGLE_FAN, TYPE_SCREEN, fan, 4);
	run();
	check("fan", 32 * 32, count_pixels(NEW));
	begin_shape();
	go(INDEX_ADDRESS, indices);
	draw(TRIANGLES, TYPE_SCREEN | INDEX_BYTES, square, 4);
	list_end()[-1] = (u32)DRAW << 24 | TRIANGLES << 16 | sizeof indices;
	run();
	check("indices", 32 * 32, count_pixels(NEW));
}

static void examine_points(void)
{
	const struct vertex points[] = {
		{0, 0, NEW, 1, 1, NEW_DEPTH, 0},
		{0, 0, NEW, 9, 5, NEW_DEPTH, 0},
		{0, 0, NEW, 63, 63, NEW_DEPTH, 0},
	};

	begin_shape();
	draw(POINTS, TYPE_SCREEN, points, 3);
	run();
	check("points", 3, count_pixels(NEW));
	check("points-place", NEW, pixel(9, 5));
	begin_shape();
	draw(LINES, TYPE_SCREEN, points, 2);
	run();
	measure("line-pixels", count_pixels(NEW));
}

/* The first three corners of the square are clockwise on the screen. */
static void examine_culling(void)
{
	for (int order = 0; order < 2; order++) {
		begin_shape();
		command(CULLING, 1);
		command(CULLING_ORDER, order);
		draw(TRIANGLES, TYPE_SCREEN, square, 3);
		run();
		check(order ? "culling-1" : "culling-0", order ? NEW : OLD, pixel(4, 4));
	}
}

void examine_shapes(void)
{
	examine_rectangle();
	examine_triangles();
	examine_points();
	examine_culling();
}

/* The matrix has `rows` values in each of four columns, and it moves X by `move`. */
static void set_matrix(enum command select, enum command value, int rows, float move)
{
	command(select, 0);
	for (int column = 0; column < 4; column++)
		for (int row = 0; row < rows; row++)
			command_float(value, column == 3 && row == 0 ? move : column == row);
}

/* A coordinate from -1 to 1 goes to the pixels 0 to 64, and Y goes up. All numbers are powers
 * of 2 or their multiples, so the division by W has no error. */
static void draw_model(float move)
{
	static const float viewport[] = {SIZE / 2, -SIZE / 2, 0, CENTER, CENTER, NEW_DEPTH};
	const struct vertex corners[] = {
		{0, 0, OTHER, -HALF, HALF, 0, 0},
		{0, 0, NEW, HALF, -HALF, 0, 0},
	};

	begin_shape();
	set_matrix(WORLD_SELECT, WORLD_VALUE, 3, move);
	set_matrix(VIEW_SELECT, VIEW_VALUE, 3, 0);
	set_matrix(PROJECTION_SELECT, PROJECTION_VALUE, 4, 0);
	for (int i = 0; i < 6; i++)
		command_float(VIEWPORT + i, viewport[i]);
	command(SCREEN_X, (CENTER - SIZE / 2) * 16);
	command(SCREEN_Y, (CENTER - SIZE / 2) * 16);
	draw(RECTANGLES, TYPE_MODEL, corners, 2);
	run();
}

void examine_transformation(void)
{
	draw_model(0);
	check("model", 32 * 32, count_pixels(NEW));
	check("model-first", NEW, pixel(16, 16));
	check("model-last", NEW, pixel(47, 47));
	draw_model(0.25f);
	check("world", 32 * 32, count_pixels(NEW));
	check("world-first", NEW, pixel(24, 16));
	check("world-last", NEW, pixel(55, 47));
}
