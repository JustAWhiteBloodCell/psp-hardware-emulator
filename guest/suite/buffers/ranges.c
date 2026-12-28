/* The four address ranges of the graphics memory. A model in the main memory gives the expected
 * bytes. The rule is in docs/hardware/graphics-memory.md#second-range */
#include "../common/report.h"
#include "areas.h"
#include "targets.h"

/* No other part of the program uses these two color buffers. Their 64 KiB are one complete block
 * for each width. */
enum { FIRST_BUFFER = 24, BUFFER_WORDS = STRIDE * SIZE };
enum { AREA_WORDS = 2 * BUFFER_WORDS, AREA = AREA_WORDS * 4 };
enum { RANGES = 4, RANGE_BYTES = 0x200000, UNIT = 32, UNITS = AREA / UNIT };
enum { WIDTHS = 5 };

static const u32 widths[WIDTHS] = {0, 0x200, 0x400, 0x800, 0x1000};

static union {
	u32 words[AREA_WORDS];
	u16 halves[AREA_WORDS * 2];
	u8 bytes[AREA];
} model;

static volatile void *address(int range, u32 offset)
{
	return (volatile u8 *)colors(FIRST_BUFFER) + range * RANGE_BYTES + offset;
}

/* The bits from 5 to log2(width) - 1 move up, and the highest one becomes bit 5. */
static u32 rotate(u32 offset, u32 width)
{
	u32 bits = width - UNIT, moved = (offset & bits) << 1;

	return (offset & ~bits) | (moved & bits) | (moved & width) / (width / UNIT);
}

static u32 exchange_bits_9_and_10(u32 offset)
{
	return (offset & ~0x600) | (offset & 0x200) << 1 | (offset & 0x400) >> 1;
}

/* The byte of the first range that this offset of a range shows. */
static u32 find_place(int range, u32 offset, u32 width)
{
	if (range % 2 == 0)
		return offset;
	if (range == 3)
		offset = width ? rotate(offset, width) : exchange_bits_9_and_10(offset);
	return offset ^ (width ? 8 * width + 0x40 : 0x600);
}

/* All words are different. */
static void fill(u32 first)
{
	for (int i = 0; i < AREA_WORDS; i++)
		*(volatile u32 *)address(0, i * 4) = model.words[i] = first + i * 0x10003u;
}

static u32 count_words(int range, u32 width, u32 mask)
{
	u32 count = 0;

	for (u32 offset = 0; offset < AREA; offset += 4) {
		u32 word = *(volatile u32 *)address(range, offset);

		count += ((word ^ model.words[find_place(range, offset, width) / 4]) & mask) == 0;
	}
	return count;
}

/* A user program can only set the width, and this program does not change it. Thus it finds the
 * width that explains all words of the second and the fourth range. */
static u32 find_width(void)
{
	u32 width = 0, fits = 0;

	fill(0x01020304);
	for (int i = 0; i < WIDTHS; i++) {
		if (count_words(1, widths[i], ~0u) != AREA_WORDS ||
		    count_words(3, widths[i], ~0u) != AREA_WORDS)
			continue;
		width = widths[i];
		fits++;
	}
	check("ranges-one-width-fits", 1, fits);
	measure("ranges-width", width);
	check("ranges-third", AREA_WORDS, count_words(2, width, ~0u));
	return width;
}

/* One place in each unit, at a different part of the unit. */
static u32 find_offset(int unit, int size)
{
	return unit * UNIT + unit * size % UNIT;
}

static void write(int range, u32 width, int unit, int size)
{
	u32 offset = find_offset(unit, size), place = find_place(range, offset, width);
	u32 value = 0xA5C30F1Eu + unit * 0x01234567u + range * 0x11111111u;

	if (size == 4)
		*(volatile u32 *)address(range, offset) = model.words[place / 4] = value;
	else if (size == 2)
		*(volatile u16 *)address(range, offset) = model.halves[place / 2] = value;
	else
		*(volatile u8 *)address(range, offset) = model.bytes[place] = value;
}

static int is_correct(int range, u32 width, int unit, int size)
{
	u32 offset = find_offset(unit, size), place = find_place(range, offset, width);

	if (size == 4)
		return *(volatile u32 *)address(range, offset) == model.words[place / 4];
	if (size == 2)
		return *(volatile u16 *)address(range, offset) == model.halves[place / 2];
	return *(volatile u8 *)address(range, offset) == model.bytes[place];
}

/* The CPU writes through each range and reads through all of them. All other bytes stay. */
static void examine_size(const char *name, const char *name_of_rest, u32 width, int size)
{
	u32 count = 0, rest = 0;

	for (int from = 0; from < RANGES; from++) {
		fill(0x10203040 * (from + 1));
		for (int unit = 0; unit < UNITS; unit++)
			write(from, width, unit, size);
		for (int to = 0; to < RANGES; to++)
			for (int unit = 0; unit < UNITS; unit++)
				count += is_correct(to, width, unit, size);
		rest += count_words(0, width, ~0u);
	}
	check(name, RANGES * RANGES * UNITS, count);
	check(name_of_rest, RANGES * AREA_WORDS, rest);
}

static void draw_buffer_and_model(int number, int set)
{
	begin_target(FIRST_BUFFER + number, 0);
	draw_tiles(set);
	run();
	for (int y = 0; y < SIZE; y++)
		for (int x = 0; x < SIZE; x++)
			model.words[number * BUFFER_WORDS + y * STRIDE + x] = tile_color(set, x, y);
}

/* A picture always goes into the first range. The other ranges show it in their sequence. */
static void examine_picture(u32 width)
{
	fill(0x55667788);
	draw_buffer_and_model(0, 0);
	draw_buffer_and_model(1, 1);
	check("ranges-picture-second", AREA_WORDS, count_words(1, width, COLOR_BITS));
	check("ranges-picture-fourth", AREA_WORDS, count_words(3, width, COLOR_BITS));
}

void examine_ranges(void)
{
	u32 width = find_width();

	examine_size("ranges-words", "ranges-words-rest", width, 4);
	examine_size("ranges-halves", "ranges-halves-rest", width, 2);
	examine_size("ranges-bytes", "ranges-bytes-rest", width, 1);
	examine_picture(width);
}
