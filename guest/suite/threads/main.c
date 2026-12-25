/* Examines threads and what they wait for. See docs/feature-suite.md#first-group
 *
 * All expected values are `documented` in the headers of PSPSDK: pspthreadman.h for the
 * functions and pspkerror.h for the errors.
 * https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/user/pspthreadman.h */
#include <pspkernel.h>
#include <pspkerror.h>
#include "../common/report.h"

PSP_MODULE_INFO("SuiteThreads", PSP_MODULE_USER, 1, 0);

enum {
	CHECKS = 20,
	STACK = 0x1000,
	FIRST = 0x10,
	HIGH = 0x18,
	LOW = 0x30,
	SHORT = 2000,
	LONG = 20000,
	EXIT_STATUS = 0x1234,
	USER_PARTITION = 2,
	WORD = 0x5A17C0DE,
};

static volatile u32 seen;
static SceUID shared;

static SceUID start(SceKernelThreadEntry entry, int priority, u32 argument)
{
	SceUID thread = sceKernelCreateThread("worker", entry, priority, STACK, PSP_THREAD_ATTR_USER, 0);

	sceKernelStartThread(thread, sizeof argument, &argument);
	return thread;
}

static void finish(SceUID thread)
{
	sceKernelWaitThreadEnd(thread, 0);
	sceKernelDeleteThread(thread);
}

/* The digits in `seen` give the sequence of the threads. */
static int add_digit(SceSize size, void *argument)
{
	(void)size;
	seen = seen << 4 | *(u32 *)argument;
	return EXIT_STATUS;
}

static void examine_priorities(void)
{
	int old = sceKernelGetThreadCurrentPriority();
	SceUID low, high;

	sceKernelChangeThreadPriority(0, FIRST);
	check("priority-change", FIRST, sceKernelGetThreadCurrentPriority());
	seen = 0;
	low = start(add_digit, LOW, 1);
	high = start(add_digit, HIGH, 2);
	check("priority-wait", 0, seen);
	sceKernelWaitThreadEnd(low, 0);
	check("priority-sequence", 0x21, seen);
	check("exit-status", EXIT_STATUS, sceKernelGetThreadExitStatus(low));
	finish(low);
	finish(high);
	sceKernelChangeThreadPriority(0, old);
}

static int sleep_one_time(SceSize size, void *argument)
{
	(void)size, (void)argument;
	seen = 1;
	sceKernelSleepThread();
	seen = 2;
	return 0;
}

static void examine_sleep(void)
{
	SceUID thread;
	u32 before = sceKernelGetSystemTimeLow();

	sceKernelDelayThread(SHORT);
	check("delay-is-not-short", 1, sceKernelGetSystemTimeLow() - before >= SHORT);
	seen = 0;
	thread = start(sleep_one_time, HIGH, 0);
	sceKernelDelayThread(SHORT);
	check("sleep", 1, seen);
	sceKernelWakeupThread(thread);
	finish(thread);
	check("wake-up", 2, seen);
}

static int wait_for_sema(SceSize size, void *argument)
{
	(void)size, (void)argument;
	seen = sceKernelWaitSema(shared, 1, 0) == 0;
	return 0;
}

static void examine_semaphores(void)
{
	SceUInt timeout = SHORT;
	SceUID thread;

	shared = sceKernelCreateSema("sema", 0, 1, 2, 0);
	check("sema-poll", 0, sceKernelPollSema(shared, 1));
	check("sema-empty", SCE_KERNEL_ERROR_SEMA_ZERO, sceKernelPollSema(shared, 1));
	check("sema-timeout", SCE_KERNEL_ERROR_WAIT_TIMEOUT, sceKernelWaitSema(shared, 1, &timeout));
	check("sema-too-many", SCE_KERNEL_ERROR_SEMA_OVF, sceKernelSignalSema(shared, 3));
	seen = 0;
	thread = start(wait_for_sema, HIGH, 0);
	sceKernelSignalSema(shared, 1);
	finish(thread);
	check("sema-signal", 1, seen);
	sceKernelDeleteSema(shared);
}

static int set_flag(SceSize size, void *argument)
{
	(void)size;
	sceKernelDelayThread(SHORT);
	return sceKernelSetEventFlag(shared, *(u32 *)argument);
}

static void examine_event_flags(void)
{
	u32 bits = 0;
	SceUID thread;

	shared = sceKernelCreateEventFlag("flag", PSP_EVENT_WAITSINGLE, 1, 0);
	check("flag-absent", SCE_KERNEL_ERROR_EVF_COND,
	      sceKernelPollEventFlag(shared, 6, PSP_EVENT_WAITOR, &bits));
	thread = start(set_flag, HIGH, 6);
	sceKernelWaitEventFlag(shared, 6, PSP_EVENT_WAITAND | PSP_EVENT_WAITCLEAR, &bits, 0);
	check("flag-wait", 7, bits);
	finish(thread);
	check("flag-clear", SCE_KERNEL_ERROR_EVF_COND,
	      sceKernelPollEventFlag(shared, 6, PSP_EVENT_WAITOR, &bits));
	sceKernelDeleteEventFlag(shared);
}

static int send_word(SceSize size, void *argument)
{
	(void)size;
	sceKernelDelayThread(SHORT);
	return sceKernelSendMsgPipe(shared, argument, sizeof(u32), 0, 0, 0);
}

static void examine_pipes(void)
{
	u32 word = 0;
	SceUInt timeout = LONG;
	SceUID thread;

	shared = sceKernelCreateMsgPipe("pipe", USER_PARTITION, 0, (void *)0x100, 0);
	thread = start(send_word, HIGH, WORD);
	check("pipe-wait", 0, sceKernelReceiveMsgPipe(shared, &word, sizeof word, 0, 0, &timeout));
	check("pipe-data", WORD, word);
	finish(thread);
	sceKernelDeleteMsgPipe(shared);
}

static int remember(int count, int argument, void *common)
{
	(void)count;
	seen = argument + (u32)common;
	return 0;
}

static SceUInt ring(void *common)
{
	seen = (u32)common;
	return 0;
}

static void examine_callbacks(void)
{
	SceUID callback = sceKernelCreateCallback("callback", remember, (void *)0x100);

	seen = 0;
	sceKernelNotifyCallback(callback, 5);
	check("callback-waits", 0, seen);
	sceKernelCheckCallback();
	check("callback-runs", 0x105, seen);
	sceKernelDeleteCallback(callback);
	sceKernelSetAlarm(SHORT, ring, (void *)WORD);
	sceKernelDelayThread(LONG);
	check("alarm", WORD, seen);
}

static void examine(void)
{
	examine_priorities();
	examine_sleep();
	examine_semaphores();
	examine_event_flags();
	examine_pipes();
	examine_callbacks();
}

START_PROGRAM("threads", CHECKS, examine)
