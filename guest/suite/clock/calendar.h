/* The checks of the calendar. They do not use the present time. */
#ifndef CALENDAR_H
#define CALENDAR_H

#include <psprtc.h>

/* The number of the ticks in one second is `documented` in rtc.c of uOFW. See main.c. */
#define SECOND 1000000ull
#define DAY (86400 * SECOND)

/* The tick of this date at the given hour, minute and second. */
u64 tick_of(int year, int month, int day, int hour, int minute, int second);

void examine_calendar(void);

#endif
