#include "draw.h"

#include <pspge.h>
#include <pspkernel.h>

enum { LIST_SIZE = 1024, MOST_VERTICES = 128, DEPTH_OFFSET = 0x8000 };

/* The graphics memory without the cache of the CPU. */
#define PIXELS ((volatile u32 *)0x44000000)
#define LAST_PLACE ((SIZE - 1) << 10 | (SIZE - 1))
#define CLEAR_ALL 0x701
#define COLOR_BITS 0xFFFFFFu

static u32 list[LIST_SIZE] __attribute__((aligned(64)));
static struct vertex pool[MOST_VERTICES] __attribute__((aligned(64)));
static int size, used;

/* A switch that is not here has the value 0. */
static const struct {
	u8 number;
	u32 argument;
} settings[] = {
	{REGION_END, LAST_PLACE}, {SCISSOR_END, LAST_PLACE}, {DEPTH_LAST, 0xFFFF},
	{COLOR_BUFFER, 0}, {COLOR_STRIDE, 4 << 16 | SIZE},
	{DEPTH_BUFFER, DEPTH_OFFSET}, {DEPTH_STRIDE, 4 << 16 | SIZE}, {PIXEL_FORMAT, 3},
};

static const u8 zeros[] = {
	OFFSET, REGION_START, LIGHTING, DEPTH_CLAMP, CULLING, TEXTURE, FOG, DITHER, BLENDING,
	ALPHA_TEST, DEPTH_TEST, STENCIL_TEST, SMOOTH_LINES, COLOR_TEST, LOGIC, SCREEN_X, SCREEN_Y,
	SMOOTH_SHADING, CLEAR_MODE, SCISSOR_START, DEPTH_FIRST, NO_DEPTH_WRITES, COLOR_MASK,
	ALPHA_MASK, TEXTURE_MAPPING, TEXTURE_MODE, TEXTURE_FILTER, TEXTURE_CLAMP, TEXTURE_LEVEL,
};

void command(enum command number, u32 argument)
{
	list[size++] = (u32)number << 24 | (argument & 0xFFFFFF);
}

void command_float(enum command number, float value)
{
	union {
		float value;
		u32 bits;
	} number_bits = {value};

	command(number, number_bits.bits >> 8);
}

void command_address(enum command low, enum command high, const void *address, u32 stride)
{
	command(low, (u32)address);
	command(high, ((u32)address >> 24 & 15) << 16 | stride);
}

u32 *list_end(void)
{
	return &list[size];
}

void go(enum command number, const void *address)
{
	command(BASE, ((u32)address >> 24 & 15) << 16);
	command(number, (u32)address);
}

void begin(void)
{
	size = 0;
	used = 0;
	for (unsigned i = 0; i < sizeof zeros; i++)
		command(zeros[i], 0);
	for (unsigned i = 0; i < sizeof settings / sizeof settings[0]; i++)
		command(settings[i].number, settings[i].argument);
}

void draw(enum primitive primitive, u32 type, const struct vertex *vertices, int count)
{
	struct vertex *first = &pool[used];

	for (int i = 0; i < count; i++)
		pool[used++] = vertices[i];
	command(VERTEX_TYPE, type);
	go(VERTEX_ADDRESS, first);
	command(DRAW, primitive << 16 | count);
}

/* The first corner has a different color, because the GE uses only the color of the second one. */
void rectangle(int left, int top, int right, int bottom, u32 color, int depth)
{
	const struct vertex corners[] = {
		{0, 0, ~color, left, top, depth, 0},
		{right - left, bottom - top, color, right, bottom, depth, 0},
	};

	draw(RECTANGLES, TYPE_SCREEN, corners, 2);
}

void clear(u32 color)
{
	command(CLEAR_MODE, CLEAR_ALL);
	rectangle(0, 0, SIZE, SIZE, color, OLD_DEPTH);
	command(CLEAR_MODE, 0);
}

int start_list(u32 *stall, int callback)
{
	command(FINISH, 0);
	command(END, 0);
	sceKernelDcacheWritebackAll();
	return sceGeListEnQueue(list, stall, callback, 0);
}

void run(void)
{
	sceGeListSync(start_list(0, -1), 0);
}

u32 pixel(int x, int y)
{
	return PIXELS[y * SIZE + x] & COLOR_BITS;
}

u32 alpha(int x, int y)
{
	return PIXELS[y * SIZE + x] >> 24;
}

u32 count_pixels(u32 color)
{
	u32 count = 0;

	for (int i = 0; i < SIZE * SIZE; i++)
		count += pixel(i % SIZE, i / SIZE) == color;
	return count;
}
