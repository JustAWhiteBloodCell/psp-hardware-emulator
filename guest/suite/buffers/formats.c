/* The same bytes as a buffer with a different format, and with a different stride. */
#include "../common/report.h"
#include "areas.h"
#include "targets.h"

enum { SIDE = 16, LINE = 40 };

#define FIRST 0x102030u
#define NEW 0x80C010u
#define THIRD 0x6080A0u

static u32 two_pixels(u32 pixel)
{
	return pixel << 16 | pixel;
}

/* Red is in the low bits, and the low bits of each color are absent. */
static u32 two_pixels_565(u32 color)
{
	u32 pixel = (color >> 19 & 31) << 11 | (color >> 10 & 63) << 5 | (color >> 3 & 31);

	return two_pixels(pixel);
}

static u32 count_words(int left, int top, int right, int bottom, u32 word)
{
	u32 count = 0;

	for (int y = top; y < bottom; y++)
		for (int x = left; x < right; x++)
			count += colors(0)[y * STRIDE + x] == word;
	return count;
}

/* A line of RGB565 with two times the pixels has the same number of bytes. */
static void examine_format(void)
{
	begin_target(0, 0);
	clear(FIRST);
	use_colors(0, FORMAT_565, STRIDE * 2);
	rectangle(0, 0, SIDE * 2, SIDE, NEW, NEW_DEPTH);
	use_colors(0, FORMAT_8888, STRIDE);
	rectangle(SIDE, 0, SIDE * 2, SIDE, THIRD, NEW_DEPTH);
	run();
	check("format-new", SIDE * SIDE, count_words(0, 0, SIDE, SIDE, two_pixels_565(NEW)));
	check("format-back", SIDE * SIDE, count_color(0, THIRD));
	check("format-rest", PIXELS - 2 * SIDE * SIDE, count_color(0, FIRST));
}

/* All bits of alpha are 1, so the rule for its low bits is not important. */
static void examine_alpha_format(const char *name, enum target_format format, u32 pixel)
{
	begin_target(0, 0);
	clear(FIRST);
	use_colors(0, format, STRIDE * 2);
	rectangle_with_alpha(0, 0, SIDE * 2, SIDE, NEW | 0xFF000000);
	run();
	check(name, PIXELS,
	      count_words(0, 0, SIDE, SIDE, two_pixels(pixel)) + count_color(0, FIRST));
}

/* With half of the stride, two lines are one line of the first buffer. */
static void examine_stride(void)
{
	begin_target(0, 0);
	clear(FIRST);
	run();
	begin_target(0, 1);
	use_colors(0, FORMAT_8888, STRIDE / 2);
	rectangle(0, LINE, SIZE, LINE + 2, NEW, NEW_DEPTH);
	run();
	check("stride-line", STRIDE, count_part(0, 0, LINE / 2, STRIDE, LINE / 2 + 1, NEW));
	check("stride-rest", PIXELS - SIZE, count_color(0, FIRST));
}

void examine_formats(void)
{
	examine_format();
	examine_alpha_format("format-5551", FORMAT_5551, 1 << 15 | (NEW >> 19 & 31) << 10 |
	                     (NEW >> 11 & 31) << 5 | (NEW >> 3 & 31));
	examine_alpha_format("format-4444", FORMAT_4444, 15 << 12 | (NEW >> 20 & 15) << 8 |
	                     (NEW >> 12 & 15) << 4 | (NEW >> 4 & 15));
	examine_stride();
}
