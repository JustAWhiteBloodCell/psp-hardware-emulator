#include "cells.h"

#include <pspdisplay.h>

enum {
	WIDTH = 480,
	HEIGHT = 272,
	STRIDE = 512,
	BORDER = 8,
	COLUMNS = 16,
	CELL = 28,
	SPACE = 4,
	LEFT = 16,
	TOP = 24,
};

#define GRAY 0xFF606060u
#define BLACK 0xFF000000u

/* The last part of the graphics memory, without the cache. The programs for the graphics
 * engine use the first part. */
#define PICTURE ((u32 *)0x44100000)

static void fill(int left, int top, int width, int height, u32 color)
{
	for (int y = top; y < top + height; y++)
		for (int x = left; x < left + width; x++)
			PICTURE[y * STRIDE + x] = color;
}

void draw_cell(int number, u32 color)
{
	int left = LEFT + number % COLUMNS * CELL;
	int top = TOP + number / COLUMNS * CELL;

	fill(left, top, CELL - SPACE, CELL - SPACE, color);
}

void draw_border(u32 color)
{
	fill(0, 0, WIDTH, BORDER, color);
	fill(0, HEIGHT - BORDER, WIDTH, BORDER, color);
	fill(0, 0, BORDER, HEIGHT, color);
	fill(WIDTH - BORDER, 0, BORDER, HEIGHT, color);
}

void show_cells(int count)
{
	fill(0, 0, WIDTH, HEIGHT, BLACK);
	for (int i = 0; i < count; i++)
		draw_cell(i, GRAY);
	show_picture();
}

void show_picture(void)
{
	sceDisplaySetMode(0, WIDTH, HEIGHT);
	sceDisplaySetFrameBuf(PICTURE, STRIDE, PSP_DISPLAY_PIXEL_FORMAT_8888,
			      PSP_DISPLAY_SETBUF_NEXTFRAME);
}
