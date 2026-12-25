/* Measures the frames and changes the buffer. See docs/feature-suite.md#display */
#include <pspdisplay.h>
#include <pspkernel.h>
#include "../common/cells.h"
#include "../common/report.h"

PSP_MODULE_INFO("SuiteDisplay", PSP_MODULE_USER, 1, 0);

/* 9 MHz, 525 pixels in a line and 286 lines, 14 of them without a picture.
 * See docs/hardware/display.md#timing-of-the-lcd */
enum { FRAMES = 60, LINES = 286, BLANK_LINES = 14, LINE_PIXELS = 525, PIXELS_IN_MICROSECOND = 9 };
/* Each end of a measurement can be one line late, because the timer counts complete lines. */
enum { LATE_LINES = 2, CHECKS = 25, WIDTH = 480, HEIGHT = 272, STRIDE = 512 };

/* The first part of the graphics memory. The cells are in the last part. */
#define FIRST_BUFFER 0x04000000u
#define SECOND_BUFFER 0x04088000u
#define ADDRESS_BITS 0x1FFFFFFFu

struct buffer {
	void *address;
	int stride, format;
};

static u32 time_of(u32 lines)
{
	return lines * LINE_PIXELS / PIXELS_IN_MICROSECOND;
}

static int is_near(u32 expected, u32 value, u32 tolerance)
{
	return value + tolerance >= expected && value <= expected + tolerance;
}

static void examine_time(void)
{
	u32 time, lines, frames;

	sceDisplayWaitVblankStart();
	time = sceKernelGetSystemTimeLow();
	lines = sceDisplayGetAccumulatedHcount();
	frames = sceDisplayGetVcount();
	for (int i = 0; i < FRAMES; i++)
		sceDisplayWaitVblankStart();
	time = sceKernelGetSystemTimeLow() - time;
	lines = sceDisplayGetAccumulatedHcount() - lines;
	frames = sceDisplayGetVcount() - frames;
	measure("time-of-frames", time);
	measure("lines-of-frames", lines);
	check("frame-count", FRAMES, frames);
	check("frame-time", 1, is_near(time_of(FRAMES * LINES), time, time_of(LATE_LINES)));
	check("frame-lines", 1, is_near(FRAMES * LINES, lines, LATE_LINES));
	check("frame-rate", 5994, sceDisplayGetFramePerSec() * 100);
}

static void examine_blank(void)
{
	u32 time, line;
	int is_blank;

	/* A result goes to the stick, and this needs more time than the vertical blank. */
	sceDisplayWaitVblankStart();
	time = sceKernelGetSystemTimeLow();
	is_blank = sceDisplayIsVblank();
	line = sceDisplayGetCurrentHcount();
	while (sceDisplayIsVblank())
		;
	time = sceKernelGetSystemTimeLow() - time;
	check("blank-start", 1, is_blank);
	measure("blank-line", line);
	measure("blank-time", time);
	check("blank-length", 1, is_near(time_of(BLANK_LINES), time, time_of(LATE_LINES)));
	sceDisplayWaitVblankStart();
	sceKernelDelayThread(time_of(LINES / 2));
	is_blank = sceDisplayIsVblank();
	line = sceDisplayGetCurrentHcount();
	check("blank-end", 0, is_blank);
	check("middle-line", 1, is_near(LINES / 2, line, LATE_LINES));
}

static struct buffer read_buffer(int sync)
{
	struct buffer buffer = {0, 0, -1};

	sceDisplayGetFrameBuf(&buffer.address, &buffer.stride, &buffer.format, sync);
	return buffer;
}

static u32 address_of(int sync)
{
	return (u32)read_buffer(sync).address & ADDRESS_BITS;
}

static int set_buffer(u32 address, int format, int sync)
{
	return sceDisplaySetFrameBuf((void *)address, STRIDE, format, sync);
}

/* Leaves the last line of a frame, so the next vertical blank is not near. */
static void wait_for_start_of_picture(void)
{
	sceDisplayWaitVblankStart();
	sceKernelDelayThread(time_of(2 * BLANK_LINES));
}

static void examine_formats(void)
{
	static const char *const names[] = {"format-565", "format-5551", "format-4444", "format-8888"};

	for (int format = 0; format <= PSP_DISPLAY_PIXEL_FORMAT_8888; format++) {
		struct buffer buffer;

		set_buffer(FIRST_BUFFER, format, PSP_DISPLAY_SETBUF_NEXTVSYNC);
		sceDisplayWaitVblankStart();
		buffer = read_buffer(PSP_DISPLAY_SETBUF_NEXTHSYNC);
		check(names[format], format, buffer.format);
		check("format-stride", STRIDE, buffer.stride);
	}
}

/* The format does not change here, because a change to a different one must wait. */
static void examine_change(void)
{
	wait_for_start_of_picture();
	check("change-next-frame", 0,
	      set_buffer(SECOND_BUFFER, PSP_DISPLAY_PIXEL_FORMAT_8888, PSP_DISPLAY_SETBUF_NEXTVSYNC));
	check("change-waits", FIRST_BUFFER, address_of(PSP_DISPLAY_SETBUF_NEXTHSYNC));
	check("change-prepared", SECOND_BUFFER, address_of(PSP_DISPLAY_SETBUF_NEXTVSYNC));
	sceDisplayWaitVblankStart();
	check("change-complete", SECOND_BUFFER, address_of(PSP_DISPLAY_SETBUF_NEXTHSYNC));
	wait_for_start_of_picture();
	check("change-now", 0,
	      set_buffer(FIRST_BUFFER, PSP_DISPLAY_PIXEL_FORMAT_8888, PSP_DISPLAY_SETBUF_NEXTHSYNC));
	sceKernelDelayThread(time_of(LATE_LINES));
	check("change-now-complete", FIRST_BUFFER, address_of(PSP_DISPLAY_SETBUF_NEXTHSYNC));
	measure("wrong-stride", sceDisplaySetFrameBuf((void *)FIRST_BUFFER, STRIDE + 1,
	                                              PSP_DISPLAY_PIXEL_FORMAT_8888,
	                                              PSP_DISPLAY_SETBUF_NEXTVSYNC));
}

static void examine(void)
{
	int mode = -1, width = 0, height = 0;

	sceDisplayGetMode(&mode, &width, &height);
	check("mode", PSP_DISPLAY_MODE_LCD, mode);
	check("mode-width", WIDTH, width);
	check("mode-height", HEIGHT, height);
	examine_time();
	examine_blank();
	examine_formats();
	examine_change();
	show_picture();
}

START_PROGRAM("display", CHECKS, examine)
