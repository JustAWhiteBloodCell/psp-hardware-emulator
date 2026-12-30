/* Writes the result of a program of the feature suite. See docs/feature-suite.md#result-of-a-program */
#ifndef REPORT_H
#define REPORT_H

#include <psptypes.h>

/* Calls `examine` in a thread, and shows the result after it. `checks` is the number of calls
 * of `check` in it. The macro START_PROGRAM of this file gives the first function. */
int report_program(const char *name, int checks, void (*examine)(void), SceSize size, void *path);

/* Gives the path of a file that is with the program, on the disc or on the stick. */
enum { REPORT_PATH_SIZE = 64 };
void report_data_path(char *path, const char *file);

void check(const char *name, u32 expected, u32 value);
void measure(const char *name, u32 value);

/* The firmware does not permit this function to our program. Then do no more checks. */
void refused(const char *name, u32 error);

/* The firmware does not have this function. Then do no more checks. */
void absent(const char *name, u32 error);

#define START_PROGRAM(name, checks, examine) \
	int _start(SceSize size, void *path) \
	{ \
		return report_program(name, checks, examine, size, path); \
	}

#endif
