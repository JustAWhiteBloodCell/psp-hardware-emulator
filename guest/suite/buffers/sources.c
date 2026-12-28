/* The GE draws the bytes of vertices and of a palette, and a later list uses them. */
#include "../common/report.h"
#include "areas.h"
#include "targets.h"

enum { DRAWN = 3, TARGET = 0, WORDS = sizeof(struct vertex) / 4, COLORS = 16 };
enum { SIDE = 16, LOG_SIDE = 4, TEXTURE_INDEX8 = 5, REPLACE = 3, LEFT = 8, TOP = 8, BOTTOM = 40 };

#define OLD 0x445566u
#define NEW 0x80C010u

static u8 indices[SIDE * SIDE] __attribute__((aligned(16)));

static void draw_vertices_as_pixels(void)
{
	const union {
		struct vertex vertices[2];
		u32 words[2 * WORDS];
	} corners = {{
		{0, 0, 0, LEFT, TOP, NEW_DEPTH, 0},
		{0, 0, NEW, BOTTOM, BOTTOM, NEW_DEPTH, 0},
	}};

	begin_target(DRAWN, DRAWN);
	for (int i = 0; i < 2 * WORDS; i++)
		draw_word(i, 0, corners.words[i]);
	run();
}

static void examine_vertices(void)
{
	draw_vertices_as_pixels();
	begin_target(TARGET, TARGET);
	clear(OLD);
	command(VERTEX_TYPE, TYPE_SCREEN);
	go(VERTEX_ADDRESS, color_address(DRAWN));
	command(DRAW, RECTANGLES << 16 | 2);
	run();
	check("vertices-inside", (BOTTOM - LEFT) * (BOTTOM - TOP), count_part(TARGET, LEFT, TOP, BOTTOM, BOTTOM, NEW));
	check("vertices-outside", PIXELS - (BOTTOM - LEFT) * (BOTTOM - TOP), count_color(TARGET, OLD));
}

static u32 palette_color(int set, int number)
{
	return (0x101010u * number + 0x000F07u + set * 0x0A0000u) & COLOR_BITS;
}

static void draw_palette_as_pixels(int set)
{
	begin_target(DRAWN, DRAWN);
	for (int i = 0; i < COLORS; i++)
		draw_word(i, 0, palette_color(set, i) | 0xFF000000);
	run();
}

static void draw_with_palette(void)
{
	const struct vertex corners[] = {
		{0, 0, 0, 0, 0, NEW_DEPTH, 0},
		{SIDE, SIDE, 0, SIDE, SIDE, NEW_DEPTH, 0},
	};

	begin_target(TARGET, TARGET);
	clear(OLD);
	command(TEXTURE, 1);
	command_address(TEXTURE_ADDRESS, TEXTURE_STRIDE, indices, SIDE);
	command(TEXTURE_SIZE, LOG_SIDE << 8 | LOG_SIDE);
	command(TEXTURE_FORMAT, TEXTURE_INDEX8);
	command(TEXTURE_EFFECT, REPLACE);
	command_address(PALETTE_ADDRESS, PALETTE_HIGH, color_address(DRAWN), 0);
	command(PALETTE_FORMAT, 0xFF << 8 | FORMAT_8888);
	command(PALETTE_LOAD, COLORS / 8);
	command(TEXTURE_CLEAR_CACHE, 0);
	draw(RECTANGLES, TYPE_SCREEN, corners, 2);
	run();
}

static void examine_palette(int set, const char *name)
{
	u32 count = 0;

	draw_palette_as_pixels(set);
	draw_with_palette();
	for (int i = 0; i < SIDE * SIDE; i++)
		count += (colors(TARGET)[i / SIDE * STRIDE + i % SIDE] & COLOR_BITS) ==
			palette_color(set, indices[i]);
	check(name, SIDE * SIDE, count);
}

void examine_sources(void)
{
	examine_vertices();
	for (int i = 0; i < SIDE * SIDE; i++)
		indices[i] = (i % SIDE + i / SIDE * 3) % COLORS;
	examine_palette(0, "palette-first");
	examine_palette(1, "palette-second");
}
