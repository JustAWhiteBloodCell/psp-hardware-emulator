/* The CPU writes and reads drawn buffers between two lists. */
#include "../common/report.h"
#include "areas.h"
#include "targets.h"

enum { HALF = SIZE / 2, PLACE = 5 * STRIDE + 5, BYTE_PLACE = 9 * STRIDE + 9 };

#define FIRST 0x102030u
#define SECOND 0x807060u
#define THIRD 0x40C020u
#define WORD 0x99AABBCCu

static u32 outside_word(int place)
{
	return 0xA5000000u + place * 0x010203u;
}

/* The pixels after the drawn ones of each line. */
static void write_outside(int number, u32 change)
{
	for (int i = 0; i < STRIDE * SIZE; i++)
		if (i % STRIDE >= SIZE)
			colors(number)[i] = outside_word(i) ^ change;
}

static u32 count_outside(int number, u32 change)
{
	u32 count = 0;

	for (int i = 0; i < STRIDE * SIZE; i++)
		count += i % STRIDE >= SIZE && colors(number)[i] == (outside_word(i) ^ change);
	return count;
}

static void draw_one(int number, u32 color)
{
	begin_target(number, number);
	clear(color);
	run();
}

static void draw_corner(int number, u32 color)
{
	begin_target(number, number);
	rectangle(HALF, HALF, SIZE, SIZE, color, NEW_DEPTH);
	run();
}

/* The first use of the buffer by the CPU after each draw is a write. */
static void examine_writes(void)
{
	write_outside(0, 0);
	draw_one(0, FIRST);
	colors(0)[PLACE] = WORD;
	((volatile u8 *)&colors(0)[BYTE_PLACE])[1] = 0xEE;
	draw_corner(0, SECOND);
	check("write-outside-before", STRIDE * SIZE - PIXELS, count_outside(0, 0));
	check("write-word", WORD, colors(0)[PLACE]);
	check("write-byte", (FIRST & 0xFF00FF) | 0xEE00, colors(0)[BYTE_PLACE]);
	check("write-new-pixels", HALF * HALF, count_color(0, SECOND));
	check("write-old-pixels", PIXELS - HALF * HALF - 2, count_color(0, FIRST));
	draw_corner(0, THIRD);
	write_outside(0, 0xFFFFFFFF);
	draw_corner(0, SECOND);
	check("write-outside-between", STRIDE * SIZE - PIXELS, count_outside(0, 0xFFFFFFFF));
	check("write-last-pixels", HALF * HALF, count_color(0, SECOND));
}

static void examine_reads(void)
{
	draw_one(0, FIRST);
	draw_one(1, SECOND);
	draw_corner(1, THIRD);
	check("read-first", PIXELS, count_color(0, FIRST));
	draw_corner(0, SECOND);
	check("read-second", HALF * HALF, count_color(1, THIRD));
	check("read-second-rest", PIXELS - HALF * HALF, count_color(1, SECOND));
	check("read-first-again", HALF * HALF, count_color(0, SECOND));
}

void examine_access(void)
{
	examine_writes();
	examine_reads();
}
