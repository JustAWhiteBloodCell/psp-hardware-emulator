/* See docs/hardware/graphics-engine.md#curved-surfaces */
#include "../common/report.h"
#include "areas.h"
#include "figure.h"

enum { SIDE = 4, MOST_COLUMNS = 7, FORMAT_8888 = 3, REPLACE = 3, LONGEST = 0x7FFF };
enum { TRIANGLES_OF_SURFACE, LINES_OF_SURFACE, POINTS_OF_SURFACE };
enum { FIRST_EDGE = 1, LAST_EDGE = 2, BOTH_EDGES = 3 };
enum { TEXELS = 8 };

/* Color, normal and position. */
#define TYPE_NORMAL (7u << 2 | 2u << 5 | 2u << 7)

struct model_point { u32 color; s16 normal[3], position[3]; };

static struct vertex points[MOST_COLUMNS * SIDE] __attribute__((aligned(16)));
static struct model_point model_points[SIDE * SIDE] __attribute__((aligned(16)));
static u32 texels[TEXELS * TEXELS] __attribute__((aligned(16)));

/* 16 pixels between the points give a flat surface from 8 to 56. */
static const s16 even[SIDE] = {8, 24, 40, 56};

static void put_points(const s16 *columns, int count, const s16 *lines)
{
	for (int i = 0; i < count * SIDE; i++)
		points[i] = (struct vertex){0, 0, COLOR, columns[i % count], lines[i / count], NEW_DEPTH, 0};
}

static u32 surface(int columns, int lines, int edges_u, int edges_v)
{
	return edges_v << 18 | edges_u << 16 | lines << 8 | columns;
}

static void begin_surface(int divisions, int shape)
{
	begin_figure();
	command(SURFACE_DIVISIONS, divisions << 8 | divisions);
	command(SURFACE_SHAPE, shape);
	command(SURFACE_FRONT, 0);
}

static void draw_bezier(int columns, int lines)
{
	draw_figure(DRAW_BEZIER, surface(columns, lines, 0, 0), TYPE_SCREEN, points);
}

static void examine_bezier(void)
{
	static const s16 two_patches[MOST_COLUMNS] = {8, 16, 24, 32, 40, 48, 56};

	put_points(even, SIDE, even);
	begin_surface(4, TRIANGLES_OF_SURFACE);
	draw_bezier(SIDE, SIDE);
	check("bezier", ALL_PIXELS, count_correct(COLOR, 8, 8, 56, 56));
	begin_surface(0, TRIANGLES_OF_SURFACE);
	draw_bezier(SIDE, SIDE);
	check("bezier-no-divisions", ALL_PIXELS, count_correct(COLOR, 8, 8, 56, 56));
	begin_surface(4, TRIANGLES_OF_SURFACE);
	draw_bezier(SIDE, 2);
	check("bezier-few-points", ALL_PIXELS, count_correct(COLOR, 0, 0, 0, 0));
	put_points(two_patches, MOST_COLUMNS, even);
	begin_surface(2, TRIANGLES_OF_SURFACE);
	draw_bezier(MOST_COLUMNS, SIDE);
	check("bezier-patches", ALL_PIXELS, count_correct(COLOR, 8, 8, 56, 56));
}

/* Without smooth shading, the last corner of each triangle gives the color. For the first one, it
 * is the end of U. For the second one, it is the end of U and V. */
static void examine_flat_colors(void)
{
	put_points(even, SIDE, even);
	points[SIDE - 1].color = WHITE;
	points[SIDE * SIDE - 1].color = 0;
	begin_surface(1, TRIANGLES_OF_SURFACE);
	draw_bezier(SIDE, SIDE);
	check("bezier-first-triangle", WHITE, pixel(16, 16));
	check("bezier-second-triangle", 0, pixel(48, 48));
}

/* At one half, a point is (a + 3b + 3c + d) / 8. For Y of the first line, this is 24. */
static void examine_curve(void)
{
	put_points(even, SIDE, even);
	for (int i = 0; i < SIDE * SIDE; i++)
		points[i].y = i / SIDE * 8 + (i % SIDE == 1 || i % SIDE == 2 ? 32 : 0);
	begin_surface(2, POINTS_OF_SURFACE);
	draw_bezier(SIDE, SIDE);
	check("bezier-point-start", COLOR, pixel(8, 0));
	check("bezier-point-middle", COLOR, pixel(32, 24));
	check("bezier-points", 9, count_pixels(COLOR));
}

static u32 count_area(int left, int top, int right, int bottom)
{
	u32 count = 0;

	for (int y = top; y < bottom; y++)
		for (int x = left; x < right; x++)
			count += pixel(x, y) != OLD;
	return count;
}

/* One division has the two sides along V and one line between its corners, and no line along U. */
static void examine_lines(void)
{
	put_points(even, SIDE, even);
	begin_surface(1, LINES_OF_SURFACE);
	draw_bezier(SIDE, SIDE);
	check("bezier-first-side", 32, count_area(6, 16, 10, 48));
	check("bezier-last-side", 32, count_area(54, 16, 58, 48));
	check("bezier-no-line", 0, count_area(12, 6, 48, 10));
}

static void draw_spline(const s16 *columns, int edges_u, int edges_v)
{
	put_points(columns, SIDE, even);
	begin_surface(4, TRIANGLES_OF_SURFACE);
	draw_figure(DRAW_SPLINE, surface(SIDE, SIDE, edges_u, edges_v), TYPE_SCREEN, points);
}

/* Without open edges, the spline goes from its second to its third point. With one open edge, the
 * other end is a / 4 + 7b / 12 + c / 6 of the last three points, which is 40 here. */
static void examine_splines(void)
{
	static const s16 one_edge[SIDE] = {8, 24, 40, 64};

	draw_spline(even, 0, 0);
	check("spline", ALL_PIXELS, count_correct(COLOR, 24, 24, 40, 40));
	draw_spline(even, BOTH_EDGES, BOTH_EDGES);
	check("spline-edges", ALL_PIXELS, count_correct(COLOR, 8, 8, 56, 56));
	draw_spline(one_edge, FIRST_EDGE, 0);
	check("spline-first-edge", ALL_PIXELS, count_correct(COLOR, 8, 24, 40, 40));
}

/* The normals of the control points go to X, and they must have no effect. */
static u32 draw_lit_surface(int front)
{
	for (int i = 0; i < SIDE * SIDE; i++)
		model_points[i] = (struct model_point){
			COLOR, {LONGEST, 0, 0}, {MODEL_X(even[i % SIDE]), MODEL_Y(even[i / SIDE]), 0},
		};
	begin_surface(4, TRIANGLES_OF_SURFACE);
	set_light(0, 0, 1);
	command(SURFACE_FRONT, front);
	draw_figure(DRAW_BEZIER, surface(SIDE, SIDE, 0, 0), TYPE_NORMAL, model_points);
	return pixel(SIZE / 2, SIZE / 2);
}

/* U goes to the right and V goes down, so their cross product goes away from the light. */
static void examine_normals(void)
{
	check("bezier-normal", 0, draw_lit_surface(0));
	check("bezier-turned-normal", WHITE, draw_lit_surface(1));
	check("bezier-model", ALL_PIXELS, count_correct(WHITE, 8, 8, 56, 56));
}

static u32 texel(int x, int y)
{
	return x * 0x1F0300u + y * 0x051D11u + 0x020107u;
}

/* The points have no texture coordinates, so the patch shows one full texture. */
static void examine_texture(void)
{
	enum { SCALE = 48 / TEXELS, FIRST = 8 + SCALE / 2 };
	u32 count = 0;

	for (int i = 0; i < TEXELS * TEXELS; i++)
		texels[i] = texel(i % TEXELS, i / TEXELS);
	begin_surface(1, TRIANGLES_OF_SURFACE);
	command(TEXTURE, 1);
	command_address(TEXTURE_ADDRESS, TEXTURE_STRIDE, texels, TEXELS);
	command(TEXTURE_SIZE, 3 << 8 | 3);
	command(TEXTURE_FORMAT, FORMAT_8888);
	command(TEXTURE_EFFECT, REPLACE);
	command(TEXTURE_CLEAR_CACHE, 0);
	command_float(TEXTURE_SCALE, 1);
	command_float(TEXTURE_SCALE + 1, 1);
	command_float(TEXTURE_OFFSET, 0);
	command_float(TEXTURE_OFFSET + 1, 0);
	draw_figure(DRAW_BEZIER, surface(SIDE, SIDE, 0, 0), TYPE_NORMAL, model_points);
	for (int i = 0; i < TEXELS * TEXELS; i++) {
		int x = i % TEXELS, y = i / TEXELS;

		count += pixel(FIRST + SCALE * x, FIRST + SCALE * y) == texel(x, y);
	}
	check("bezier-texture", TEXELS * TEXELS, count);
}

void examine_surfaces(void)
{
	examine_bezier();
	examine_flat_colors();
	examine_curve();
	examine_lines();
	examine_splines();
	examine_normals();
	examine_texture();
}
