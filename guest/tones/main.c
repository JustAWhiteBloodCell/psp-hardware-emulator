/* Plays a different tone on each side. See docs/guest-programs.md#invented-tones */
#include <pspaudio.h>
#include <pspctrl.h>
#include <pspdisplay.h>
#include <pspkernel.h>

PSP_MODULE_INFO("InventedTones", PSP_MODULE_USER, 1, 0);

enum {
	WIDTH = 480,
	HEIGHT = 272,
	STRIDE = 512,
	SAMPLES = 1024,
	/* Approximately one second. */
	BLOCKS = 43,
	/* The lengths of the two square waves in samples: 689 Hz and 1378 Hz. */
	FIRST_WAVE = 64,
	SECOND_WAVE = 32,
	LEVEL = 8000,
	PARTS = 3,
	STACK = 0x1000,
	PRIORITY = 0x20,
};

/* The memory of the graphics engine, without the cache. */
#define PICTURE ((u32 *)0x44000000)

struct volumes {
	int left;
	int right;
};

/* Only left, only right, and then the two sides with a different volume. */
static const struct volumes parts[PARTS] = {
	{ PSP_AUDIO_VOLUME_MAX, 0 },
	{ 0, PSP_AUDIO_VOLUME_MAX },
	{ PSP_AUDIO_VOLUME_MAX, PSP_AUDIO_VOLUME_MAX / 2 },
};

static short __attribute__((aligned(64))) sound[SAMPLES][2];

static short square(int at, int length)
{
	return at % length < length / 2 ? LEVEL : -LEVEL;
}

static void make_sound(void)
{
	for (int at = 0; at < SAMPLES; at++) {
		sound[at][0] = square(at, FIRST_WAVE);
		sound[at][1] = square(at, SECOND_WAVE);
	}
}

/* Each half of the screen shows the volume of its side. */
static void draw(struct volumes volumes)
{
	for (int y = 0; y < HEIGHT; y++)
		for (int x = 0; x < WIDTH; x++) {
			int volume = x < WIDTH / 2 ? volumes.left : volumes.right;

			PICTURE[y * STRIDE + x] = (u32)(volume * 255 / PSP_AUDIO_VOLUME_MAX) << 8;
		}
}

/* HOME ends a program only if the program has this callback. */
static int leave(int first, int second, void *common)
{
	(void)first, (void)second, (void)common;
	sceKernelExitGame();
	return 0;
}

static int is_start_pressed(void)
{
	SceCtrlData input;

	sceDisplayWaitVblankStartCB();
	sceCtrlReadBufferPositive(&input, 1);
	return input.Buttons & PSP_CTRL_START;
}

static void play(int channel, struct volumes volumes)
{
	draw(volumes);
	for (int block = 0; block < BLOCKS; block++)
		sceAudioOutputPannedBlocking(channel, volumes.left, volumes.right, sound);
}

static int run(SceSize size, void *arguments)
{
	int channel = sceAudioChReserve(PSP_AUDIO_NEXT_CHANNEL, SAMPLES, PSP_AUDIO_FORMAT_STEREO);

	(void)size, (void)arguments;
	sceKernelRegisterExitCallback(sceKernelCreateCallback("leave", leave, 0));
	make_sound();
	sceDisplaySetMode(0, WIDTH, HEIGHT);
	sceDisplaySetFrameBuf(PICTURE, STRIDE, PSP_DISPLAY_PIXEL_FORMAT_8888,
			      PSP_DISPLAY_SETBUF_NEXTFRAME);
	for (int part = 0; !is_start_pressed(); part = (part + 1) % PARTS)
		play(channel, parts[part]);
	sceKernelExitGame();
	return 0;
}

/* The kernel starts the module here. The module stays after the function returns. */
int _start(SceSize size, void *arguments)
{
	SceUID thread = sceKernelCreateThread("tones", run, PRIORITY, STACK, PSP_THREAD_ATTR_USER, 0);

	return sceKernelStartThread(thread, size, arguments);
}
