/* See docs/hardware/graphics-engine.md#blending, #pixel-tests, #stencil-operations,
 * #logic-operations and #depth-buffer */
#include <stdarg.h>
#include "../common/report.h"
#include "areas.h"
#include "draw.h"

#define OLD 0x20406080u
#define NEW 0x80C08010u
#define COLOR(value) ((value) & 0xFFFFFFu)

enum operation { ADD, SUBTRACT, REVERSE, MINIMUM, MAXIMUM, DIFFERENCE };
enum factor { SOURCE_ALPHA = 2, INVERSE_SOURCE_ALPHA = 3, FIXED = 10 };
enum { REPLACE_STENCIL = 2 };

/* Draws over the old color. The commands are pairs of a number and an argument. */
static void draw_over(int commands, ...)
{
	va_list pairs;

	begin();
	clear(OLD);
	va_start(pairs, commands);
	while (commands--) {
		enum command number = va_arg(pairs, enum command);

		command(number, va_arg(pairs, u32));
	}
	va_end(pairs);
	rectangle(0, 0, SIZE, SIZE, NEW, NEW_DEPTH);
	run();
}

static int limit(int value)
{
	return value < 0 ? 0 : value > 255 ? 255 : value;
}

static int combine(enum operation operation, int new, int new_factor, int old, int old_factor)
{
	int source = (2 * new + 1) * (2 * new_factor + 1) / 1024;
	int target = (2 * old + 1) * (2 * old_factor + 1) / 1024;

	switch (operation) {
	case ADD: return limit(source + target);
	case SUBTRACT: return limit(source - target);
	case REVERSE: return limit(target - source);
	case MINIMUM: return new < old ? new : old;
	case MAXIMUM: return new > old ? new : old;
	case DIFFERENCE: return new > old ? new - old : old - new;
	}
	return -1;
}

static u32 expect_blend(enum operation operation, int new_factor, int old_factor)
{
	u32 result = 0;

	for (int shift = 0; shift < 24; shift += 8)
		result |= (u32)combine(operation, NEW >> shift & 255, new_factor,
		                       OLD >> shift & 255, old_factor) << shift;
	return result;
}

static void examine_blending(void)
{
	static const char *const names[] = {
		"blend-add", "blend-subtract", "blend-reverse", "blend-minimum", "blend-maximum",
		"blend-difference",
	};

	draw_over(2, BLENDING, 1, BLEND_FUNCTION, INVERSE_SOURCE_ALPHA << 4 | SOURCE_ALPHA);
	check("blend-alpha", expect_blend(ADD, NEW >> 24, 255 - (NEW >> 24)), pixel(5, 5));
	for (int operation = ADD; operation <= DIFFERENCE; operation++) {
		draw_over(4, BLENDING, 1, BLEND_FUNCTION, operation << 8 | FIXED << 4 | FIXED,
		          BLEND_SOURCE, 0xFFFFFF, BLEND_TARGET, 0xC0C0C0);
		check(names[operation], expect_blend(operation, 0xFF, 0xC0), pixel(5, 5));
	}
}

/* The alpha of the new color is 0x80. */
static void examine_alpha_and_color_test(void)
{
	draw_over(2, ALPHA_TEST, 1, ALPHA_COMPARISON, 0xFF << 16 | 0x7F << 8 | GREATER);
	check("alpha-pass", COLOR(NEW), pixel(5, 5));
	draw_over(2, ALPHA_TEST, 1, ALPHA_COMPARISON, 0xFF << 16 | 0x80 << 8 | GREATER);
	check("alpha-fail", COLOR(OLD), pixel(5, 5));
	draw_over(4, COLOR_TEST, 1, COLOR_COMPARISON, EQUAL, COLOR_REFERENCE, COLOR(NEW),
	          COLOR_TEST_MASK, 0xFFFFFF);
	check("color-pass", COLOR(NEW), pixel(5, 5));
	draw_over(4, COLOR_TEST, 1, COLOR_COMPARISON, EQUAL, COLOR_REFERENCE, COLOR(NEW) ^ 1,
	          COLOR_TEST_MASK, 0xFFFFFF);
	check("color-fail", COLOR(OLD), pixel(5, 5));
}

/* The stencil value is the alpha of the old color, 0x20. */
static void examine_stencil(void)
{
	draw_over(1, ALPHA_TEST, 0);
	check("alpha-stays", OLD >> 24, alpha(5, 5));
	draw_over(3, STENCIL_TEST, 1, STENCIL_COMPARISON, 0xFF << 16 | 0x20 << 8 | EQUAL,
	          STENCIL_OPERATION, 0);
	check("stencil-pass", COLOR(NEW), pixel(5, 5));
	draw_over(3, STENCIL_TEST, 1, STENCIL_COMPARISON, 0xFF << 16 | 0x21 << 8 | EQUAL,
	          STENCIL_OPERATION, REPLACE_STENCIL);
	check("stencil-fail", COLOR(OLD), pixel(5, 5));
	check("stencil-replace", 0x21, alpha(5, 5));
}

/* The old depth is 200, and the new one is 100. */
static void examine_depth(void)
{
	draw_over(2, DEPTH_TEST, 1, DEPTH_COMPARISON, LESS);
	check("depth-pass", COLOR(NEW), pixel(5, 5));
	draw_over(2, DEPTH_TEST, 1, DEPTH_COMPARISON, GREATER);
	check("depth-fail", COLOR(OLD), pixel(5, 5));
	for (int is_off = 0; is_off < 2; is_off++) {
		begin();
		clear(OLD);
		command(DEPTH_TEST, 1);
		command(DEPTH_COMPARISON, LESS);
		command(NO_DEPTH_WRITES, is_off);
		rectangle(0, 0, SIZE, SIZE, NEW, NEW_DEPTH);
		rectangle(0, 0, SIZE, SIZE, 0x123456, NEW_DEPTH + 1);
		run();
		check(is_off ? "depth-no-write" : "depth-write", is_off ? 0x123456 : COLOR(NEW),
		      pixel(5, 5));
	}
}

/* RGB565 has red in the low bits, and it drops the low bits of each color. */
static void examine_writes(void)
{
	draw_over(2, LOGIC, 1, LOGIC_OPERATION, 6);
	check("logic-xor", COLOR(NEW ^ OLD), pixel(5, 5));
	draw_over(1, COLOR_MASK, 0x00FF0F);
	check("mask", COLOR((NEW & ~0x00FF0Fu) | (OLD & 0x00FF0Fu)), pixel(5, 5));
	draw_over(1, PIXEL_FORMAT, 0);
	check("format-565", (NEW >> 19 & 31) << 11 | (NEW >> 10 & 63) << 5 | (NEW >> 3 & 31),
	      pixel(5, 5) & 0xFFFF);
}

void examine_pixels(void)
{
	examine_blending();
	examine_alpha_and_color_test();
	examine_stencil();
	examine_depth();
	examine_writes();
}
