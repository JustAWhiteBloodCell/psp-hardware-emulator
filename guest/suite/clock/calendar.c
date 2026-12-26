#include "calendar.h"

#include "../common/report.h"

enum { WEEK = 7 };

/* 1970-01-01 to 2000-01-01 has 30 years with 7 leap days. */
#define DAYS_TO_2000 (30 * 365 + 7)

static const ScePspDateTime example = {2004, 2, 29, 12, 34, 56, 789012};

u64 tick_of(int year, int month, int day, int hour, int minute, int second)
{
	ScePspDateTime date = {year, month, day, hour, minute, second, 0};
	u64 tick = 0;

	sceRtcGetTick(&date, &tick);
	return tick;
}

static u64 day(int year, int month, int day)
{
	return tick_of(year, month, day, 0, 0, 0);
}

/* The rule of the Gregorian calendar. */
static void examine_months(void)
{
	check("leap-year-4", 1, sceRtcIsLeapYear(2004));
	check("leap-year-usual", 0, sceRtcIsLeapYear(2005));
	check("leap-year-100", 0, sceRtcIsLeapYear(1900));
	check("leap-year-400", 1, sceRtcIsLeapYear(2000));
	check("days-february-leap", 29, sceRtcGetDaysInMonth(2004, 2));
	check("days-february", 28, sceRtcGetDaysInMonth(2005, 2));
	check("days-april", 30, sceRtcGetDaysInMonth(2005, 4));
	check("days-december", 31, sceRtcGetDaysInMonth(2005, 12));
	measure("days-month-13", sceRtcGetDaysInMonth(2005, 13));
}

/* The sources do not agree about the number of the first day. See the page. */
static void examine_week(void)
{
	int saturday = sceRtcGetDayOfWeek(2000, 1, 1);

	measure("saturday", saturday);
	check("next-day", (saturday + 1) % WEEK, sceRtcGetDayOfWeek(2000, 1, 2));
	check("next-week", saturday, sceRtcGetDayOfWeek(2000, 1, 8));
	check("week-leap-day", (sceRtcGetDayOfWeek(2004, 2, 28) + 2) % WEEK, sceRtcGetDayOfWeek(2004, 3, 1));
	check("week-no-leap-day", (sceRtcGetDayOfWeek(2005, 2, 28) + 1) % WEEK,
	      sceRtcGetDayOfWeek(2005, 3, 1));
}

static int validity(ScePspDateTime date)
{
	return sceRtcCheckValid(&date);
}

/* PSPSDK and rtc.prx of 1.50 have different numbers for these errors. See the page. */
static void examine_small_units(void)
{
	int minute = validity((ScePspDateTime){2005, 1, 1, 0, 60, 0, 0});
	int second = validity((ScePspDateTime){2005, 1, 1, 0, 0, 60, 0});
	int microsecond = validity((ScePspDateTime){2005, 1, 1, 0, 0, 0, SECOND});

	check("invalid-minute", 1, minute < 0);
	check("invalid-second", 1, second < 0);
	check("invalid-microsecond", 1, microsecond < 0);
	measure("minute-error", minute);
	measure("second-error", second);
	measure("microsecond-error", microsecond);
}

static void examine_validity(void)
{
	check("valid", 0, validity(example));
	check("invalid-year", PSP_TIME_INVALID_YEAR, validity((ScePspDateTime){0, 1, 1, 0, 0, 0, 0}));
	check("invalid-month", PSP_TIME_INVALID_MONTH, validity((ScePspDateTime){2005, 13, 1, 0, 0, 0, 0}));
	check("invalid-day", PSP_TIME_INVALID_DAY, validity((ScePspDateTime){2005, 2, 29, 0, 0, 0, 0}));
	check("invalid-hour", PSP_TIME_INVALID_HOUR, validity((ScePspDateTime){2005, 1, 1, 24, 0, 0, 0}));
	examine_small_units();
}

static int is_equal(const ScePspDateTime *left, const ScePspDateTime *right)
{
	return left->year == right->year && left->month == right->month && left->day == right->day &&
	       left->hour == right->hour && left->minute == right->minute &&
	       left->second == right->second && left->microsecond == right->microsecond;
}

static void examine_ticks(void)
{
	ScePspDateTime date = {0};
	u64 tick = 0, first = day(1, 1, 1);

	check("tick-of-date", 0, sceRtcGetTick(&example, &tick));
	check("date-of-tick", 0, sceRtcSetTick(&date, &tick));
	check("same-date", 1, is_equal(&date, &example));
	check("ticks-of-day", 1, tick - day(2004, 2, 29) == (12 * 3600 + 34 * 60 + 56) * SECOND + 789012);
	check("ticks-leap-day", 1, day(2004, 3, 1) - day(2004, 2, 28) == 2 * DAY);
	check("ticks-30-years", 1, day(2000, 1, 1) - day(1970, 1, 1) == DAYS_TO_2000 * DAY);
	measure("first-tick-low", first);
	measure("first-tick-high", first >> 32);
}

static void examine_order(void)
{
	/* The upper halves are different, and the lower halves have the opposite sequence. */
	u64 early = 0x00000001ffffffffull, late = 0x0000000200000000ull;

	check("compare-equal", 0, sceRtcCompareTick(&early, &early));
	check("compare-early", 1, sceRtcCompareTick(&early, &late) < 0);
	check("compare-late", 1, sceRtcCompareTick(&late, &early) > 0);
}

static void examine_additions(void)
{
	u64 start = tick_of(2004, 2, 28, 23, 59, 59), result = 0;

	sceRtcTickAddTicks(&result, &start, 5);
	check("add-ticks", 1, result == start + 5);
	sceRtcTickAddMicroseconds(&result, &start, 7);
	check("add-microseconds", 1, result == start + 7);
	sceRtcTickAddSeconds(&result, &start, 1);
	check("add-second", 1, result == day(2004, 2, 29));
	sceRtcTickAddMinutes(&result, &start, 90);
	check("add-minutes", 1, result == start + 90 * 60 * SECOND);
	sceRtcTickAddHours(&result, &start, 25);
	check("add-hours", 1, result == start + 25 * 3600 * SECOND);
	sceRtcTickAddDays(&result, &start, -1);
	check("remove-day", 1, result == start - DAY);
	sceRtcTickAddWeeks(&result, &start, 2);
	check("add-weeks", 1, result == start + 2 * WEEK * DAY);
}

static int day_after(int (*add)(u64 *, const u64 *, int), u64 start)
{
	ScePspDateTime date = {0};
	u64 result = 0;

	add(&result, &start, 1);
	sceRtcSetTick(&date, &result);
	return date.month << 8 | date.day;
}

static void examine_long_additions(void)
{
	u64 start = tick_of(2003, 12, 15, 1, 2, 3), result = 0;

	sceRtcTickAddMonths(&result, &start, 2);
	check("add-months", 1, result == tick_of(2004, 2, 15, 1, 2, 3));
	sceRtcTickAddMonths(&result, &start, -12);
	check("remove-months", 1, result == tick_of(2002, 12, 15, 1, 2, 3));
	sceRtcTickAddYears(&result, &start, 3);
	check("add-years", 1, result == tick_of(2006, 12, 15, 1, 2, 3));
	/* No source tells what a day that does not exist becomes. */
	measure("month-after-31-january", day_after(sceRtcTickAddMonths, day(2005, 1, 31)));
	measure("year-after-29-february", day_after(sceRtcTickAddYears, day(2004, 2, 29)));
}

static int starts_with(const char *text, const char *start)
{
	while (*start && *text == *start)
		text++, start++;
	return !*start;
}

static void examine_text(void)
{
	u64 tick = tick_of(2004, 2, 29, 12, 34, 56), result = 0;
	char text[64] = {0};

	check("text-to-tick", 0, sceRtcParseRFC3339(&result, "2004-02-29T12:34:56Z"));
	check("text-is-tick", 1, result == tick);
	sceRtcParseRFC3339(&result, "2004-02-29T14:04:56+01:30");
	check("text-with-zone", 1, result == tick);
	check("tick-to-text", 0, sceRtcFormatRFC3339(text, &tick, 0));
	check("text", 1, starts_with(text, "2004-02-29T12:34:56"));
	sceRtcFormatRFC3339(text, &tick, 90);
	check("text-of-zone", 1, starts_with(text, "2004-02-29T14:04:56"));
}

void examine_calendar(void)
{
	examine_months();
	examine_week();
	examine_validity();
	examine_ticks();
	examine_order();
	examine_additions();
	examine_long_additions();
	examine_text();
}
