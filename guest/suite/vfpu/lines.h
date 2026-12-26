/* Calculations that a console did. See docs/feature-suite.md#vfpu */
#ifndef LINES_H
#define LINES_H

#include <psptypes.h>

enum { MOST_OPERANDS = 32, MOST_RESULTS = 16 };

struct line {
	void (*run)(const u32 *operands, u32 *results);
	/* The operand with the number n is `base | (mix(n + 1) & mask)`. */
	u32 base, mask, index;
	int operands, results;
	const u32 *expected;
};

struct group {
	const char *name;
	int first, count;
};

extern const struct line lines[];
extern const struct group groups[];
extern const int group_count;

#endif
