/* A drawn buffer as a texture for a different buffer, in one list. */
#include "../common/report.h"
#include "areas.h"
#include "targets.h"

enum { SOURCE = 0, OLD_COPY = 1, NEW_COPY = 2 };

/* Each pixel has its own color. The columns and the rows are in two lists, because one list has
 * no space for all of them. */
static void draw_columns_and_rows(void)
{
	for (int is_row = 0; is_row < 2; is_row++) {
		begin_target(SOURCE, 0);
		use_colors(SOURCE, FORMAT_8888, SIZE);
		command(COLOR_MASK, is_row ? 0xFF00FF : 0xFFFF00);
		for (int i = 0; i < SIZE; i++)
			if (is_row)
				rectangle(0, i, SIZE, i + 1, i << 8, NEW_DEPTH);
			else
				rectangle(i, 0, i + 1, SIZE, i, NEW_DEPTH);
		run();
	}
}

/* A block has 4 pixels in each line, and 8 lines. See docs/hardware/graphics-engine.md#texture-data */
static u32 expect_swizzled(int x, int y)
{
	int place = y / 8 * 8 * SIZE + x / 4 * 32 + y % 8 * 4 + x % 4;

	return place / SIZE << 8 | place % SIZE;
}

static void examine_swizzled(void)
{
	u32 count = 0;

	begin_target(SOURCE, 0);
	clear(0);
	run();
	draw_columns_and_rows();
	begin_target(OLD_COPY, 0);
	clear(0xFFFFFF);
	draw_as_texture(SOURCE, SIZE, 1);
	run();
	for (int i = 0; i < PIXELS; i++)
		count += (colors(OLD_COPY)[i / SIZE * STRIDE + i % SIZE] & COLOR_BITS) ==
			expect_swizzled(i % SIZE, i / SIZE);
	check("texture-swizzled", PIXELS, count);
}

static void examine_linear(void)
{
	begin_target(SOURCE, 0);
	draw_tiles(0);
	use_colors(OLD_COPY, FORMAT_8888, STRIDE);
	clear(0);
	draw_buffer(SOURCE);
	/* The next draw must not change the first copy. */
	use_colors(SOURCE, FORMAT_8888, STRIDE);
	draw_tiles(1);
	run();
	check("texture-old", PIXELS, count_tiles(OLD_COPY, 0));
	begin_target(NEW_COPY, 0);
	clear(0);
	draw_buffer(SOURCE);
	run();
	check("texture-new", PIXELS, count_tiles(NEW_COPY, 1));
	check("texture-source", PIXELS, count_tiles(SOURCE, 1));
}

void examine_textures(void)
{
	examine_linear();
	examine_swizzled();
}
