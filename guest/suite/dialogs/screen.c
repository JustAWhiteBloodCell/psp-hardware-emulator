#include "screen.h"

#include <pspdisplay.h>
#include <pspge.h>
#include <pspkernel.h>

#include "../graphics/commands.h"

enum { WIDTH = 480, HEIGHT = 272, STRIDE = 512, BUFFER_SIZE = STRIDE * HEIGHT * 4 };
enum { LIST_SIZE = 64, STEP = 8, WAIT_FOR_END = 0, FORMAT_8888 = 3 };

/* A sprite in through mode with a color of 32 bits and a position of 16 bits. */
#define TYPE_SPRITE (7u << 2 | 2u << 7 | 1u << 23)
#define CLEAR_COLOR_AND_ALPHA 0x301
#define GRAPHICS_MEMORY 0x04000000u
#define UNCACHED 0x40000000u
#define LAST_PLACE ((HEIGHT - 1) << 10 | (WIDTH - 1))

struct corner {
	u32 color;
	s16 x, y;
	u16 z, unused;
};

static u32 list[LIST_SIZE] __attribute__((aligned(64)));
static struct corner corners[2] __attribute__((aligned(64)));
static int size, hidden;

static const u8 zeros[] = {
	OFFSET, REGION_START, LIGHTING, CULLING, TEXTURE, FOG, DITHER, BLENDING, ALPHA_TEST,
	DEPTH_TEST, STENCIL_TEST, COLOR_TEST, LOGIC, SCISSOR_START, COLOR_MASK, ALPHA_MASK,
};

static void command(enum command number, u32 argument)
{
	list[size++] = (u32)number << 24 | (argument & 0xFFFFFF);
}

static u32 buffer_address(void)
{
	return GRAPHICS_MEMORY + hidden * BUFFER_SIZE;
}

static void set_buffer(void)
{
	for (unsigned i = 0; i < sizeof zeros; i++)
		command(zeros[i], 0);
	command(COLOR_BUFFER, buffer_address());
	command(COLOR_STRIDE, (GRAPHICS_MEMORY >> 24) << 16 | STRIDE);
	command(PIXEL_FORMAT, FORMAT_8888);
	command(REGION_END, LAST_PLACE);
	command(SCISSOR_END, LAST_PLACE);
}

static void fill(u32 color)
{
	corners[0] = (struct corner){.color = color};
	corners[1] = (struct corner){.color = color, .x = WIDTH, .y = HEIGHT};
	command(CLEAR_MODE, CLEAR_COLOR_AND_ALPHA);
	command(VERTEX_TYPE, TYPE_SPRITE);
	command(BASE, ((u32)corners >> 24 & 15) << 16);
	command(VERTEX_ADDRESS, (u32)corners);
	command(DRAW, RECTANGLES << 16 | 2);
	command(CLEAR_MODE, 0);
}

void draw_background(u32 color)
{
	size = 0;
	set_buffer();
	fill(color);
	command(FINISH, 0);
	command(END, 0);
	sceKernelDcacheWritebackAll();
	sceGeListSync(sceGeListEnQueue(list, 0, -1, 0), WAIT_FOR_END);
}

u32 count_changes(u32 color)
{
	const volatile u32 *pixels = (const volatile u32 *)(buffer_address() | UNCACHED);
	u32 count = 0;

	sceGeDrawSync(WAIT_FOR_END);
	for (int y = 0; y < HEIGHT; y += STEP)
		for (int x = 0; x < WIDTH; x += STEP)
			count += (pixels[y * STRIDE + x] ^ color) << 8 != 0;
	return count;
}

void show_buffer(void)
{
	sceGeDrawSync(WAIT_FOR_END);
	sceDisplayWaitVblankStart();
	sceDisplaySetFrameBuf((void *)(buffer_address() | UNCACHED), STRIDE,
			      PSP_DISPLAY_PIXEL_FORMAT_8888, PSP_DISPLAY_SETBUF_NEXTFRAME);
	sceDisplayWaitVblankStart();
	hidden ^= 1;
}
