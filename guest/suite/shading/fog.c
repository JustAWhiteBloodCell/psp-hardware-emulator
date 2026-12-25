/* See docs/hardware/graphics-engine.md#fog and #smooth-colors */
#include "../common/report.h"
#include "../graphics/draw.h"
#include "areas.h"
#include "model_vertex.h"

enum { SIDE = 32, STEP = 4, BLUE = 64 };

#define OLD 0x112233u
#define NEW 0x80C010u
#define HAZE 0x4060F0u

static u32 mix(int level)
{
	u32 result = 0;

	for (int shift = 0; shift < 24; shift += 8)
		result |= ((NEW >> shift & 255) * level + (HAZE >> shift & 255) * (255 - level) + 255) / 256
		          << shift;
	return result;
}

static u32 draw_fog(float end, int depth)
{
	const struct vertex corners[] = {
		{0, 0, NEW, -HALF, HALF, depth, 0},
		{0, 0, NEW, HALF, -HALF, depth, 0},
	};

	begin();
	clear(OLD);
	set_model(0);
	command(FOG, 1);
	command_float(FOG_END, end);
	command_float(FOG_SLOPE, 1);
	command(FOG_COLOR, HAZE);
	draw(RECTANGLES, TYPE_MODEL, corners, 2);
	run();
	return pixel(SIZE / 2, SIZE / 2);
}

/* The value is (depth + end) * slope, and the level is 256 times this value. */
void examine_fog(void)
{
	check("fog-none", mix(255), draw_fog(2, 0));
	check("fog-half", mix(128), draw_fog(0.5f, 0));
	check("fog-full", mix(0), draw_fog(-1, 0));
	check("fog-depth", mix(64), draw_fog(0.5f, -HALF / 2));
}

/* The sides are powers of 2, so the change for each pixel is exact. The center of a pixel is
 * half a pixel from its corner. */
static u32 expect_smooth(int x, int y)
{
	return BLUE << 16 | (STEP * y + STEP / 2) << 8 | (STEP * x + STEP / 2);
}

void examine_smooth_colors(void)
{
	const struct vertex corners[] = {
		{0, 0, BLUE << 16, 0, 0, NEW_DEPTH, 0},
		{0, 0, BLUE << 16 | SIDE * STEP, SIDE, 0, NEW_DEPTH, 0},
		{0, 0, BLUE << 16 | SIDE * STEP << 8, 0, SIDE, NEW_DEPTH, 0},
	};
	int inside = 0, correct = 0;

	begin();
	clear(OLD);
	command(SMOOTH_SHADING, 1);
	draw(TRIANGLES, TYPE_SCREEN, corners, 3);
	run();
	/* The centers on the long side are not in the triangle. */
	for (int y = 0; y < SIDE; y++)
		for (int x = 0; x + y < SIDE - 1; x++) {
			inside++;
			correct += pixel(x, y) == expect_smooth(x, y);
		}
	check("smooth-first", expect_smooth(0, 0), pixel(0, 0));
	check("smooth-middle", expect_smooth(20, 5), pixel(20, 5));
	check("smooth", inside, correct);
}
