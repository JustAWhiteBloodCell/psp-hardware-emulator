/* The queue of the firmware, and the commands that change the way through a list.
 * The meaning of the results is in pspge.h of PSPSDK. */
#include <pspge.h>
#include <pspkernel.h>
#include "../common/report.h"
#include "areas.h"
#include "draw.h"

#define FIRST 0x102030u
#define SECOND 0x807060u

enum { TIME = 50 * 1000 };

static volatile int finishes;

static void count_finish(int id, void *argument)
{
	(void)id;
	finishes += (int)argument;
}

static void examine_queue(void)
{
	PspGeCallbackData functions = {0, 0, count_finish, (void *)3};
	int callback = sceGeSetCallback(&functions), id;

	begin();
	clear(FIRST);
	id = start_list(0, callback);
	check("list-start", 1, id >= 0);
	check("list-done", PSP_GE_LIST_DONE, sceGeListSync(id, 0));
	check("list-draws", FIRST, pixel(5, 5));
	sceKernelDelayThread(TIME);
	check("finish-callback", 3, finishes);
	sceGeUnsetCallback(callback);
}

/* The GE waits at the stall address until the CPU moves it. */
static void examine_stall(void)
{
	u32 *stall;
	int id;

	begin();
	clear(FIRST);
	stall = list_end();
	rectangle(0, 0, SIZE, SIZE, SECOND, NEW_DEPTH);
	id = start_list(stall, -1);
	sceKernelDelayThread(TIME);
	measure("stall-state", sceGeListSync(id, 1));
	check("stall-before", FIRST, pixel(5, 5));
	check("stall-move", 1, sceGeListUpdateStallAddr(id, 0) >= 0);
	sceGeListSync(id, 0);
	check("stall-after", SECOND, pixel(5, 5));
}

/* The jump goes over the part, and two calls run it. */
static void examine_call(void)
{
	u32 *jump, *part;

	begin();
	clear(FIRST);
	go(JUMP, list_end());
	jump = list_end() - 1;
	part = list_end();
	command(BLENDING, 1);
	rectangle(0, 0, SIZE, SIZE, 0x010101, NEW_DEPTH);
	command(RETURN, 0);
	*jump = (u32)JUMP << 24 | ((u32)list_end() & 0xFFFFFF);
	/* Source + target, with fixed factors of 1. */
	command(BLEND_FUNCTION, 0xAA);
	command(BLEND_SOURCE, 0xFFFFFF);
	command(BLEND_TARGET, 0xFFFFFF);
	go(CALL, part);
	go(CALL, part);
	run();
	check("call", FIRST + 0x020202, pixel(5, 5));
}

void examine_lists(void)
{
	examine_queue();
	examine_stall();
	examine_call();
	check("draw-sync", PSP_GE_LIST_DONE, sceGeDrawSync(0));
}
