/* Our own program for the PSP. See docs/guest-programs.md. */
#include <pspctrl.h>
#include <pspdisplay.h>
#include <pspkernel.h>

PSP_MODULE_INFO("InventedColors", PSP_MODULE_USER, 1, 0);

enum {
	WIDTH = 480,
	HEIGHT = 272,
	STRIDE = 512,
	CELLS = 12,
	CELL_WIDTH = WIDTH / CELLS,
	CELLS_TOP = 200,
	CELLS_BOTTOM = 240,
	MARGIN = 4,
	STACK = 0x1000,
	PRIORITY = 0x20,
};

/* The memory of the graphics engine, without the cache. */
#define PICTURE ((u32 *)0x44000000)

#define COLOR(red, green, blue) ((u32)(blue) << 16 | (u32)(green) << 8 | (u32)(red))

/* One cell of the last line shows each button. */
static const u32 buttons[CELLS] = {
	PSP_CTRL_UP, PSP_CTRL_RIGHT, PSP_CTRL_DOWN, PSP_CTRL_LEFT,
	PSP_CTRL_TRIANGLE, PSP_CTRL_CIRCLE, PSP_CTRL_CROSS, PSP_CTRL_SQUARE,
	PSP_CTRL_LTRIGGER, PSP_CTRL_RTRIGGER, PSP_CTRL_SELECT, PSP_CTRL_START,
};

static u32 cell_color(int x, u32 pressed)
{
	int cell = x / CELL_WIDTH;
	int inside = x % CELL_WIDTH;

	if (inside < MARGIN || inside >= CELL_WIDTH - MARGIN)
		return COLOR(0, 0, 0);
	return pressed & buttons[cell] ? COLOR(255, 220, 0) : COLOR(60, 60, 60);
}

static void draw_colors(void)
{
	for (int y = 0; y < HEIGHT; y++)
		for (int x = 0; x < WIDTH; x++)
			PICTURE[y * STRIDE + x] = COLOR(x / 2, y * 15 / 16, 255 - x / 2);
}

static void draw_buttons(u32 pressed)
{
	for (int y = CELLS_TOP; y < CELLS_BOTTOM; y++)
		for (int x = 0; x < WIDTH; x++)
			PICTURE[y * STRIDE + x] = cell_color(x, pressed);
}

/* HOME ends a program only if the program has this callback. */
static int leave(int first, int second, void *common)
{
	(void)first, (void)second, (void)common;
	sceKernelExitGame();
	return 0;
}

static int run(SceSize size, void *arguments)
{
	SceCtrlData input;

	(void)size, (void)arguments;
	sceKernelRegisterExitCallback(sceKernelCreateCallback("leave", leave, 0));
	draw_colors();
	draw_buttons(0);
	sceDisplaySetMode(0, WIDTH, HEIGHT);
	sceDisplaySetFrameBuf(PICTURE, STRIDE, PSP_DISPLAY_PIXEL_FORMAT_8888,
			      PSP_DISPLAY_SETBUF_NEXTFRAME);
	do {
		sceDisplayWaitVblankStartCB();
		sceCtrlReadBufferPositive(&input, 1);
		draw_buttons(input.Buttons);
	} while (!(input.Buttons & PSP_CTRL_START));
	sceKernelExitGame();
	return 0;
}

/* The kernel starts the module here. The module stays after the function returns. */
int _start(SceSize size, void *arguments)
{
	SceUID thread = sceKernelCreateThread("colors", run, PRIORITY, STACK, PSP_THREAD_ATTR_USER, 0);

	return sceKernelStartThread(thread, size, arguments);
}
