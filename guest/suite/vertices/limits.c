/* Shapes exactly at the limits W and -W, where W is 1. The GE removes a shape if all its vertices are
 * outside the same limit. See docs/hardware/graphics-engine.md#clipping */
#include "../common/report.h"
#include "areas.h"
#include "figure.h"

/* The first number after 1 with 16 bits. */
#define STEP (1 / 32768.0f)
/* Color with 32 bits, position in floating point. */
#define TYPE (7u << 2 | 3u << 7)

enum axis { X, Y, Z, AXES };
enum { SIDES = 2, CLAMPS = 2, CORNERS = 2, FAR_PIXELS = 24, NEAR_PIXELS = 16, HALF_WIDTH = 4 };

struct point { u32 color; float position[AXES]; };
struct area { int left, top, right, bottom; };

static struct point points[4] __attribute__((aligned(16)));

/* The limits are 16 pixels from the center, so a shape outside them could be visible. */
static void begin_limits(int clamp, float move)
{
	begin();
	clear(OLD);
	set_model(move);
	command_vector(VIEWPORT, NEAR_PIXELS, -NEAR_PIXELS, NEAR_PIXELS);
	command(DEPTH_CLAMP, clamp);
}

static struct point point(float x, float y, float z)
{
	return (struct point){COLOR, {x, y, z}};
}

static u32 count_area(struct area area)
{
	return count_correct(COLOR, area.left, area.top, area.right, area.bottom);
}

/* One side of the rectangle is at `limit`, and the other one is outside it. For Z, the complete
 * rectangle is at the limit. */
static void put_rectangle(enum axis axis, int sign, float limit)
{
	points[0] = point(-0.25f, 0.25f, 0);
	points[1] = point(0.25f, -0.25f, 0);
	points[0].position[axis] = limit * sign;
	points[1].position[axis] = (axis == Z ? limit : 1.5f) * sign;
}

static struct area place(enum axis axis, int sign)
{
	int center = SIZE / 2, start = sign > 0 ? NEAR_PIXELS : -FAR_PIXELS;
	int left = center + (axis == X ? start : -HALF_WIDTH);
	/* Y goes up. */
	int top = center + (axis == Y ? -start - 2 * HALF_WIDTH : -HALF_WIDTH);

	return (struct area){left, top, left + 2 * HALF_WIDTH, top + 2 * HALF_WIDTH};
}

static const struct area nothing;

/* The clamp of the depth has no effect on these limits. */
static u32 draw_at_limit(enum axis axis, int sign, float limit, struct area area)
{
	u32 count = 0;

	for (int clamp = 0; clamp < CLAMPS; clamp++) {
		begin_limits(clamp, 0);
		put_rectangle(axis, sign, limit);
		draw_figure(DRAW, RECTANGLES << 16 | CORNERS, TYPE, points);
		count += count_area(area);
	}
	return count;
}

static void examine_axes(void)
{
	static const char *const at_limit[AXES][SIDES] = {
		{"limit-x-high", "limit-x-low"},
		{"limit-y-high", "limit-y-low"},
		{"limit-z-high", "limit-z-low"},
	};
	static const char *const outside[AXES][SIDES] = {
		{"limit-x-high-outside", "limit-x-low-outside"},
		{"limit-y-high-outside", "limit-y-low-outside"},
		{"limit-z-high-outside", "limit-z-low-outside"},
	};

	for (enum axis axis = X; axis < AXES; axis++)
		for (int side = 0; side < SIDES; side++) {
			int sign = side ? -1 : 1;

			check(at_limit[axis][side], CLAMPS * ALL_PIXELS,
			      draw_at_limit(axis, sign, 1, place(axis, sign)));
			check(outside[axis][side], CLAMPS * ALL_PIXELS,
			      draw_at_limit(axis, sign, 1 + STEP, nothing));
		}
}

/* With the clamp of the depth, the GE clips a triangle only if a vertex has Z < -W. */
static u32 draw_triangles(float z, struct area area)
{
	begin_limits(1, 0);
	for (int i = 0; i < 4; i++)
		points[i] = point(i % 2 ? 0.25f : -0.25f, i / 2 ? -0.25f : 0.25f, z);
	draw_figure(DRAW, TRIANGLE_STRIP << 16 | 4, TYPE, points);
	return count_area(area);
}

static u32 draw_moved(float x, float move, struct area area)
{
	begin_limits(0, move);
	put_rectangle(X, 1, x);
	points[1].position[X] -= move;
	draw_figure(DRAW, RECTANGLES << 16 | CORNERS, TYPE, points);
	return count_area(area);
}

/* The GE keeps 16 bits of a position and of a sum, and removes the others.
 * See docs/hardware/graphics-engine.md#precision-of-the-matrices */
static void examine_bits(void)
{
	check("limit-position-17-bits", ALL_PIXELS, draw_moved(1 + STEP / 2, 0, place(X, 1)));
	check("limit-sum-17-bits", ALL_PIXELS, draw_moved(0.5f + STEP / 2, 0.5f, place(X, 1)));
	check("limit-sum-outside", ALL_PIXELS, draw_moved(0.5f + STEP, 0.5f, nothing));
}

void examine_limits(void)
{
	examine_axes();
	check("limit-near-triangles", ALL_PIXELS, draw_triangles(-1, place(Z, -1)));
	check("limit-near-triangles-outside", ALL_PIXELS, draw_triangles(-1 - STEP, nothing));
	examine_bits();
}
