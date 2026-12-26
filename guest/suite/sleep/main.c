/* Starts a sleep, and examines the console after a press of the power switch.
 * See docs/feature-suite.md#sleep
 *
 * The functions and the bits of the callback are `documented` in psppower.h of PSPSDK and in
 * power_user.h of uOFW. The page has the links. */
#include <pspiofilemgr.h>
#include <pspkernel.h>
#include <psppower.h>
#include <psprtc.h>

#include "../common/pattern.h"
#include "../common/report.h"

PSP_MODULE_INFO("SuiteSleep", PSP_MODULE_USER, 1, 0);

/* A program that does not wake up leaves this file. In ms0:/SUITE, the suite would refuse it. */
#define FILE_NAME "ms0:/SLEEP.BIN"

enum { CHECKS = 12, SIZE = 4096, HALF = SIZE / 2, MODE = 0777 };
enum { MOMENT = 10000, LONGEST_WAIT = 800, STICK_WAIT = 500 };
enum { PRIORITY = 0x18, STACK = 0x1000, SLOT = 0, AUTOMATIC_SLOT = -1 };

/* This part of the graphics memory is behind the picture. */
static u8 *const graphics_memory = (u8 *)0x44100000;
static u8 kept[SIZE], bytes[SIZE];
static volatile u32 reasons, order_errors, counter;

/* The second register of the callback has the reasons. */
static int remember(int count, int reason, void *common)
{
	(void)count, (void)common;
	if ((reason & PSP_POWER_CB_RESUMING) && !(reasons & PSP_POWER_CB_SUSPENDING))
		order_errors++;
	if ((reason & PSP_POWER_CB_RESUME_COMPLETE) && !(reasons & PSP_POWER_CB_RESUMING))
		order_errors++;
	reasons |= reason;
	return 0;
}

__attribute__((noreturn)) static int count_moments(SceSize size, void *argument)
{
	(void)size, (void)argument;
	for (;;) {
		sceKernelDelayThread(MOMENT);
		counter++;
	}
}

static u64 real_time(void)
{
	u64 tick = 0;

	sceRtcGetCurrentTick(&tick);
	return tick;
}

static void write_file(void)
{
	SceUID file = sceIoOpen(FILE_NAME, PSP_O_WRONLY | PSP_O_CREAT | PSP_O_TRUNC, MODE);

	sceIoWrite(file, kept, SIZE);
	sceIoClose(file);
}

static void copy(u8 *to, const u8 *from)
{
	for (int i = 0; i < SIZE; i++)
		to[i] = from[i];
}

static int wait_for_wake_up(void)
{
	for (int i = 0; i < LONGEST_WAIT; i++) {
		if (reasons & PSP_POWER_CB_RESUME_COMPLETE)
			return 1;
		sceKernelDelayThreadCB(MOMENT);
	}
	return 0;
}

/* The stick can need some time after the wake-up, and the result file is also there. */
static SceUID open_again(int *tries)
{
	SceUID file = -1;

	for (*tries = 0; *tries < STICK_WAIT && file < 0; ++*tries) {
		file = sceIoOpen(FILE_NAME, PSP_O_RDONLY, 0);
		if (file < 0)
			sceKernelDelayThreadCB(MOMENT);
	}
	return file;
}

static void examine_files(SceUID old_file)
{
	int tries, size;
	SceUID file = open_again(&tries);

	size = sceIoRead(file, bytes, SIZE);
	sceIoClose(file);
	check("file-after", 1, file >= 0);
	check("file-size", SIZE, size);
	check("file-data", SIZE, count_pattern(bytes, 0, SIZE));
	measure("file-tries", tries);
	/* No source tells if a file stays open. */
	size = sceIoRead(old_file, bytes, HALF);
	measure("open-file-read", size);
	measure("open-file-data", size == HALF ? count_pattern(bytes, HALF, HALF) : 0);
	measure("open-file-close", sceIoClose(old_file));
}

static void examine_callback(void)
{
	check("suspending", PSP_POWER_CB_SUSPENDING, reasons & PSP_POWER_CB_SUSPENDING);
	check("resuming", PSP_POWER_CB_RESUMING, reasons & PSP_POWER_CB_RESUMING);
	check("resume-complete", PSP_POWER_CB_RESUME_COMPLETE, reasons & PSP_POWER_CB_RESUME_COMPLETE);
	check("callback-order", 0, order_errors);
	measure("reasons", reasons);
}

static void examine_thread(void)
{
	u32 before = counter;

	sceKernelDelayThread(10 * MOMENT);
	check("thread-continues", 1, counter > before);
}

static void examine_sleep(SceUID file)
{
	u64 time = real_time();
	SceInt64 system_time = sceKernelGetSystemTimeWide();
	u32 graphics, main_memory;
	int is_awake;

	/* A firmware that does not wake up leaves this line as the last one. */
	measure("request", scePowerRequestSuspend());
	is_awake = wait_for_wake_up();
	time = real_time() - time;
	system_time = sceKernelGetSystemTimeWide() - system_time;
	copy(bytes, graphics_memory);
	graphics = count_pattern(bytes, 0, SIZE);
	main_memory = count_pattern(kept, 0, SIZE);
	examine_files(file);
	check("wake-up", 1, is_awake);
	examine_callback();
	check("main-memory", SIZE, main_memory);
	check("graphics-memory", SIZE, graphics);
	measure("real-time", time);
	measure("system-time", system_time);
	examine_thread();
}

static void register_callback(void)
{
	SceUID callback = sceKernelCreateCallback("power", remember, 0);
	int slot = scePowerRegisterCallback(AUTOMATIC_SLOT, callback);

	/* PSPSDK describes the automatic slot, but 1.50 refuses it. See the page. */
	measure("automatic-slot", slot);
	if (slot >= 0)
		scePowerUnregisterCallback(slot);
	check("register", 0, scePowerRegisterCallback(SLOT, callback));
}

static void examine(void)
{
	SceUID thread = sceKernelCreateThread("count", count_moments, PRIORITY, STACK, PSP_THREAD_ATTR_USER, 0);
	SceUID file;

	register_callback();
	make_pattern(kept, 0, SIZE);
	copy(graphics_memory, kept);
	write_file();
	file = sceIoOpen(FILE_NAME, PSP_O_RDONLY, 0);
	sceIoRead(file, bytes, HALF);
	sceKernelStartThread(thread, 0, 0);
	examine_sleep(file);
	sceKernelTerminateDeleteThread(thread);
	scePowerUnregisterCallback(SLOT);
	sceIoRemove(FILE_NAME);
}

START_PROGRAM("sleep", CHECKS, examine)
