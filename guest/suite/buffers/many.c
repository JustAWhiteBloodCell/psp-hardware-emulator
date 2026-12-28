/* More color buffers and depth buffers than a renderer possibly keeps. */
#include "../common/report.h"
#include "areas.h"
#include "targets.h"

enum { BUFFERS = 12, SIDE = 20 };

#define FOUND 0xFFFFFFu

static u32 back_color(int number)
{
	return 0x203040u + number * 0x040404u;
}

static u32 front_color(int number)
{
	return 0xC0A080u - number * 0x030303u;
}

static void draw_all(void)
{
	for (int i = 0; i < BUFFERS; i++) {
		begin_target(i, i);
		clear(back_color(i));
		command(DEPTH_TEST, 1);
		command(DEPTH_COMPARISON, LESS);
		rectangle(i, i, i + SIDE, i + SIDE, front_color(i), NEW_DEPTH + i);
		run();
	}
}

static u32 count_correct(int number)
{
	return count_part(number, number, number, number + SIDE, number + SIDE, front_color(number)) +
	       count_color(number, back_color(number));
}

/* Only the pixels of the small rectangle have its depth. */
static u32 count_depths(int number)
{
	begin_target(number, number);
	command(DEPTH_TEST, 1);
	command(DEPTH_COMPARISON, EQUAL);
	rectangle(0, 0, SIZE, SIZE, FOUND, NEW_DEPTH + number);
	run();
	return count_part(number, number, number, number + SIDE, number + SIDE, FOUND) +
	       count_color(number, back_color(number));
}

void examine_many(void)
{
	u32 pixels = 0, tested = 0;

	draw_all();
	check("many-first", PIXELS, count_correct(0));
	for (int i = 1; i < BUFFERS; i++)
		pixels += count_correct(i);
	check("many-others", (BUFFERS - 1) * PIXELS, pixels);
	draw_all();
	for (int i = 0; i < BUFFERS; i++)
		tested += count_depths(i);
	check("many-depths", BUFFERS * PIXELS, tested);
}
