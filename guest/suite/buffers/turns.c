/* Two color buffers in turn with one depth buffer. A simple model gives the expected pixels. */
#include "../common/report.h"
#include "areas.h"
#include "targets.h"

enum { FRAMES = 6, SHAPES = 3, WIDTH = 30, HEIGHT = 24, SHOWN_DEPTHS = 2 };

/* The distance to the fourth address range, in depths. */
#define FOURTH_RANGE (0x600000 / 2)
#define FIRST_COLOR 0x102030u
#define DEPTH_COLOR 0x550000u

static struct {
	u32 colors[2][PIXELS];
	u16 depths[PIXELS];
} model;

struct shape {
	int left, top, depth;
	u32 color;
};

/* The depths of all shapes are different, and all are smaller than OLD_DEPTH. */
static struct shape find_shape(int number)
{
	int frame = number / SHAPES, place = number % SHAPES;

	return (struct shape){frame * 6 + place, place * 14 + frame, 20 + number * 7 % 18 * 9,
	                      0x400000 + number * 0x050B07u};
}

static void draw_in_model(int buffer, const struct shape *shape)
{
	for (int y = shape->top; y < shape->top + HEIGHT && y < SIZE; y++)
		for (int x = shape->left; x < shape->left + WIDTH && x < SIZE; x++) {
			int place = y * SIZE + x;

			if (shape->depth >= model.depths[place])
				continue;
			model.depths[place] = shape->depth;
			model.colors[buffer][place] = shape->color;
		}
}

static void clear_all(void)
{
	for (int i = 0; i < PIXELS; i++) {
		model.colors[0][i] = model.colors[1][i] = FIRST_COLOR;
		model.depths[i] = OLD_DEPTH;
	}
	begin_target(0, 0);
	clear(FIRST_COLOR);
	use_colors(1, FORMAT_8888, STRIDE);
	clear(FIRST_COLOR);
	run();
}

static void draw_frame(int frame)
{
	begin_target(frame % 2, 0);
	command(DEPTH_TEST, 1);
	command(DEPTH_COMPARISON, LESS);
	for (int i = 0; i < SHAPES; i++) {
		struct shape shape = find_shape(frame * SHAPES + i);

		rectangle(shape.left, shape.top, shape.left + WIDTH, shape.top + HEIGHT, shape.color,
		          shape.depth);
		draw_in_model(frame % 2, &shape);
	}
	run();
}

/* The color of a pixel tells which depth is in the depth buffer. No rule for the bytes of a
 * depth buffer is necessary. */
static void draw_depths(void)
{
	begin_target(SHOWN_DEPTHS, 1);
	clear(0);
	use_depths(0);
	command(DEPTH_TEST, 1);
	command(DEPTH_COMPARISON, EQUAL);
	command(NO_DEPTH_WRITES, 1);
	rectangle(0, 0, SIZE, SIZE, DEPTH_COLOR | OLD_DEPTH, OLD_DEPTH);
	for (int i = 0; i < FRAMES * SHAPES; i++) {
		int depth = find_shape(i).depth;

		rectangle(0, 0, SIZE, SIZE, DEPTH_COLOR | depth, depth);
	}
	run();
}

static u32 count_colors(int buffer)
{
	u32 count = 0;

	for (int i = 0; i < PIXELS; i++)
		count += (colors(buffer)[i / SIZE * STRIDE + i % SIZE] & COLOR_BITS) ==
			model.colors[buffer][i];
	return count;
}

static void count_depths(void)
{
	u32 count = 0, direct = 0, without_change = 0;

	for (int i = 0; i < PIXELS; i++) {
		int place = i / SIZE * STRIDE + i % SIZE;

		count += (colors(SHOWN_DEPTHS)[place] & COLOR_BITS) == (DEPTH_COLOR | model.depths[i]);
		direct += depths(0)[place] == model.depths[i];
		without_change += (depths(0) + FOURTH_RANGE)[place] == model.depths[i];
	}
	check("turns-depths", PIXELS, count);
	/* A console has a different sequence for the bytes of the depths, and the fourth range removes
	 * it. We did not measure this. See docs/hardware/graphics-memory.md#sequence-of-the-depths */
	measure("turns-depths-for-cpu", direct);
	measure("turns-depths-fourth-range", without_change);
}

void examine_turns(void)
{
	clear_all();
	for (int frame = 0; frame < FRAMES; frame++)
		draw_frame(frame);
	check("turns-first", PIXELS, count_colors(0));
	check("turns-second", PIXELS, count_colors(1));
	draw_depths();
	count_depths();
}
