/* Writes the result of a program of the feature suite. See docs/feature-suite.md#result-of-a-program */
#ifndef REPORT_H
#define REPORT_H

#include <psptypes.h>

/* Calls `examine` in a thread, and shows the result after it. `checks` is the number of calls
 * of `check` in it. The macro START_PROGRAM of this file gives the first function. */
int report_program(const char *name, int checks, void (*examine)(void), SceSize size, void *path);

void check(const char *name, u32 expected, u32 value);
void measure(const char *name, u32 value);

#define START_PROGRAM(name, checks, examine) \
	int _start(SceSize size, void *path) \
	{ \
		return report_program(name, checks, examine, size, path); \
	}

#endif
