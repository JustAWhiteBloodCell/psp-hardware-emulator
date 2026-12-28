/* Copies of the GE from a drawn buffer and to a drawn buffer. */
#include "../common/report.h"
#include "areas.h"
#include "targets.h"

enum { SIDE = 32, LEFT = 16, TOP = 24 };

#define OLD 0x445566u
#define OVER 0x00FF80u

static u32 memory[SIDE * SIDE] __attribute__((aligned(64)));

static u32 memory_color(int place)
{
	return (place * 0x030201u + 0x111111u) & COLOR_BITS;
}

static void copy(const void *source, int source_stride, void *target, int target_stride, u32 place)
{
	command_address(COPY_SOURCE, COPY_SOURCE_STRIDE, source, source_stride);
	command_address(COPY_TARGET, COPY_TARGET_STRIDE, target, target_stride);
	command(COPY_SOURCE_PLACE, 0);
	command(COPY_TARGET_PLACE, place);
	command(COPY_SIZE, (SIDE - 1) << 10 | (SIDE - 1));
	command(COPY_START, 1);
}

/* The tiles are at a different place in the second buffer. */
static u32 count_copied(int number)
{
	u32 count = 0;

	for (int i = 0; i < SIDE * SIDE; i++) {
		int x = i % SIDE, y = i / SIDE;

		count += (colors(number)[(TOP + y) * STRIDE + LEFT + x] & COLOR_BITS) == tile_color(0, x, y);
	}
	return count;
}

static void examine_two_buffers(void)
{
	begin_target(1, 1);
	clear(OLD);
	use_colors(0, FORMAT_8888, STRIDE);
	draw_tiles(0);
	copy(color_address(0), STRIDE, color_address(1), STRIDE, TOP << 10 | LEFT);
	draw_tiles(1);
	run();
	check("copy-pixels", SIDE * SIDE, count_copied(1));
	check("copy-size", PIXELS - SIDE * SIDE, count_color(1, OLD));
	check("copy-source", PIXELS, count_tiles(0, 1));
}

/* A draw after the copy goes over a part of it. */
static void examine_from_memory(void)
{
	u32 count = 0;

	for (int i = 0; i < SIDE * SIDE; i++)
		memory[i] = memory_color(i);
	begin_target(0, 0);
	clear(OLD);
	copy(memory, SIDE, color_address(0), STRIDE, 0);
	rectangle(0, 0, SIDE, SIDE / 2, OVER, NEW_DEPTH);
	run();
	for (int i = SIDE * SIDE / 2; i < SIDE * SIDE; i++)
		count += (colors(0)[i / SIDE * STRIDE + i % SIDE] & COLOR_BITS) == memory_color(i);
	check("copy-from-memory", SIDE * SIDE / 2, count);
	check("copy-draw-over", SIDE * SIDE / 2, count_color(0, OVER));
}

/* The list writes the cache back at its start, so no old line of it can come later. */
static void examine_to_memory(void)
{
	volatile u32 *result = (volatile u32 *)((u32)memory | 0x40000000);
	u32 count = 0;

	begin_target(0, 0);
	draw_tiles(2);
	copy(color_address(0), STRIDE, memory, SIDE, 0);
	run();
	for (int i = 0; i < SIDE * SIDE; i++)
		count += (result[i] & COLOR_BITS) == tile_color(2, i % SIDE, i / SIDE);
	check("copy-to-memory", SIDE * SIDE, count);
}

void examine_copies(void)
{
	examine_two_buffers();
	examine_from_memory();
	examine_to_memory();
}
