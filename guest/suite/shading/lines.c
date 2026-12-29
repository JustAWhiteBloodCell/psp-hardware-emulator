/* Lines with light. See docs/hardware/graphics-engine.md#lines and #smooth-colors */
#include "../common/report.h"
#include "areas.h"
#include "scene.h"

/* The line starts 1/4 pixel after the side of a pixel. It has a length of 32 pixels, so the change
 * of the color for 1/16 pixel is exact. */
enum { FIRST = 16, LENGTH = 32, PARTS = 16, START = 4, CENTER = 8, STEPS = LENGTH * PARTS };
/* These positions are the start, the end, and the center of pixel 32. One pixel is 1024. */
enum { START_PLACE = -16128, END_PLACE = 16640, MIDDLE_PLACE = 512, ALL_PIXELS = SIZE * SIZE };

static struct model_vertex ends[2] __attribute__((aligned(16)));

/* The normal of a dark end is away from the light. Y goes up. */
static struct model_vertex line_end(int is_vertical, int place, int is_dark)
{
	int x = is_vertical ? MIDDLE_PLACE : place, y = is_vertical ? place : MIDDLE_PLACE;

	return (struct model_vertex){VERTEX_COLOR, {0, 0, is_dark ? -ONE : ONE}, {x, -y, 0}};
}

static u32 smooth_color(u32 first, u32 last, int at)
{
	int steps = (at - FIRST) * PARTS + CENTER - START;
	u32 result = 0;

	for (int shift = 0; shift < 24; shift += 8) {
		int start = first >> shift & 255, end = last >> shift & 255;

		result |= (u32)((start * STEPS + (end - start) * steps) / STEPS) << shift;
	}
	return result;
}

/* Gives the number of correct pixels in the complete buffer. */
static u32 draw_line(int is_vertical, int is_smooth)
{
	u32 bright = lit(MATERIAL, LAMP, FULL), correct = 0;

	begin_diffuse(0, 0, 8);
	command(SMOOTH_SHADING, is_smooth);
	/* A flat line has the color of its last end. */
	ends[0] = line_end(is_vertical, START_PLACE, !is_smooth);
	ends[1] = line_end(is_vertical, END_PLACE, is_smooth);
	command(VERTEX_TYPE, TYPE_NORMAL);
	go(VERTEX_ADDRESS, ends);
	command(DRAW, LINES << 16 | 2);
	run();
	for (int i = 0; i < ALL_PIXELS; i++) {
		int x = i % SIZE, y = i / SIZE;
		int along = is_vertical ? y : x, across = is_vertical ? x : y;
		int is_inside = across == SIZE / 2 && along >= FIRST && along < FIRST + LENGTH;
		u32 color = is_smooth ? smooth_color(bright, GLOW, along) : bright;

		correct += pixel(x, y) == (is_inside ? color : OLD);
	}
	return correct;
}

void examine_lines(void)
{
	check("line-light-flat", ALL_PIXELS, draw_line(0, 0));
	check("line-light-smooth", ALL_PIXELS, draw_line(0, 1));
	check("line-light-smooth-along-y", ALL_PIXELS, draw_line(1, 1));
}
