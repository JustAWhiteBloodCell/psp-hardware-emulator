/* Compares the vector unit with selected lines of our recording from a PSP-1001.
 * See docs/feature-suite.md#vfpu */
#include <pspkernel.h>

#include "../common/report.h"
#include "lines.h"

PSP_MODULE_INFO("SuiteVfpu", PSP_MODULE_USER, 1, 0);

enum { CHECKS = 33, PRIORITY = 0x18, STACK = 0x4000 };

static u32 operands[MOST_OPERANDS] __attribute__((aligned(16)));
static u32 results[MOST_RESULTS] __attribute__((aligned(16)));

/* The recorder has the same function. */
static u32 mix(u32 value)
{
	value = (value ^ value >> 16) * 0x85EBCA6B;
	value = (value ^ value >> 13) * 0xC2B2AE35;
	return value ^ value >> 16;
}

/* Gives the first different result, or the last result if all are equal. */
static int calculate(const struct line *line)
{
	int lane = 0;

	for (int i = 0; i < MOST_OPERANDS; i++)
		operands[i] = 0;
	for (int i = 0; i < line->operands; i++)
		operands[i] = line->base | (mix(line->index * line->operands + i + 1) & line->mask);
	line->run(operands, results);
	while (lane < line->results - 1 && results[lane] == line->expected[lane])
		lane++;
	return lane;
}

/* The number of a line tells its place in lines.def, and starts at 0. */
static void examine_group(const struct group *group)
{
	u32 expected = 0, value = 0;
	int wrong_lines = 0, wrong_line = 0, wrong_lane = 0;

	for (int i = group->first; i < group->first + group->count; i++) {
		int lane = calculate(&lines[i]);

		if (wrong_lines == 0) {
			expected = lines[i].expected[lane];
			value = results[lane];
			wrong_line = i;
			wrong_lane = lane;
		}
		wrong_lines += results[lane] != lines[i].expected[lane];
	}
	check(group->name, expected, value);
	if (wrong_lines) {
		measure("wrong-lines", wrong_lines);
		measure("first-wrong-line", wrong_line);
		measure("first-wrong-lane", wrong_lane);
	}
}

static int examine_groups(SceSize size, void *argument)
{
	(void)size, (void)argument;
	for (int i = 0; i < group_count; i++)
		examine_group(&groups[i]);
	return 0;
}

/* Only a thread with this attribute can use the vector unit. */
static void examine(void)
{
	SceUID thread = sceKernelCreateThread("vfpu", examine_groups, PRIORITY, STACK,
					      PSP_THREAD_ATTR_USER | PSP_THREAD_ATTR_VFPU, 0);

	sceKernelStartThread(thread, 0, 0);
	sceKernelWaitThreadEnd(thread, 0);
	sceKernelDeleteThread(thread);
}

START_PROGRAM("vfpu", CHECKS, examine)
