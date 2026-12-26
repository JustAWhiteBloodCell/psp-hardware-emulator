/* Compares the clocks with each other, and examines the calendar. The correct time is not known.
 * See docs/feature-suite.md#clock
 *
 * The meaning of the functions is `documented` in psprtc.h, pspthreadman.h and psputils.h of PSPSDK.
 * The page gives the sources of the other facts. */
#include <pspkernel.h>
#include "../common/report.h"
#include "calendar.h"

PSP_MODULE_INFO("SuiteClock", PSP_MODULE_USER, 1, 0);

enum {
	CHECKS = 56,
	DELAY = 200000,
	/* No source gives the permitted difference, so 1 ms is a `guess`. */
	PERMITTED = 1000,
	ZONE = 90,
	NO_ZONE = 1000,
};

static u64 now(void)
{
	u64 tick = 0;

	sceRtcGetCurrentTick(&tick);
	return tick;
}

static u64 tick_of_clock(int zone)
{
	ScePspDateTime date = {0};
	u64 tick = 0;

	sceRtcGetCurrentClock(&date, zone);
	sceRtcGetTick(&date, &tick);
	return tick;
}

static int is_near(u64 value, u64 expected)
{
	u64 difference = value > expected ? value - expected : expected - value;

	return difference <= PERMITTED;
}

static void examine_system_time(void)
{
	u64 start = sceKernelGetSystemTimeWide(), start_tick = now(), time, ticks;
	u32 start_low = sceKernelGetSystemTimeLow(), low;

	sceKernelDelayThread(DELAY);
	time = sceKernelGetSystemTimeWide() - start;
	ticks = now() - start_tick;
	low = sceKernelGetSystemTimeLow() - start_low;
	/* The next lines write to the file, so all clocks are read before them. */
	check("delay", 1, time >= DELAY);
	check("delay-end", 1, is_near(time, DELAY));
	check("ticks", 1, is_near(ticks, time));
	check("low-time", 1, is_near(low, time));
	measure("delay-time", time);
	measure("delay-ticks", ticks);
}

static void examine_conversion(void)
{
	unsigned low = 0, high = 0;
	SceInt64 time = sceKernelUSec2SysClockWide(1234567);

	check("time-to-microseconds", 0, sceKernelSysClock2USecWide(time, &low, &high));
	/* The function gives seconds and microseconds, or only microseconds. See the page. */
	measure("converted-low", low);
	measure("converted-high", high);
}

/* The difference in quarters of an hour. The user selects the time zone. */
static int find_zone(u64 local, u64 utc)
{
	for (int quarter = -56; quarter <= 56; quarter++)
		if (local == utc + quarter * (SceInt64)(900 * SECOND))
			return quarter;
	return NO_ZONE;
}

static void examine_zones(void)
{
	u64 tick = now(), local = 0, back = 0;

	check("clock-of-tick", 1, is_near(tick_of_clock(0), now()));
	check("clock-of-zone", 1, is_near(tick_of_clock(ZONE), now() + ZONE * 60 * SECOND));
	check("to-local", 0, sceRtcConvertUtcToLocalTime(&tick, &local));
	check("from-local", 0, sceRtcConvertLocalTimeToUTC(&local, &back));
	check("same-tick", 1, back == tick);
	measure("zone-quarters", find_zone(local, tick));
}

static void examine(void)
{
	check("resolution", SECOND, sceRtcGetTickResolution());
	examine_calendar();
	examine_system_time();
	examine_conversion();
	examine_zones();
}

START_PROGRAM("clock", CHECKS, examine)
