/* The contents of the test files. No two sectors of a file are equal. */
#ifndef PATTERN_H
#define PATTERN_H

#include <psptypes.h>

static inline u8 pattern(u32 at)
{
	return at * 7 + (at >> 8);
}

static inline void make_pattern(u8 *bytes, u32 first, u32 size)
{
	for (u32 i = 0; i < size; i++)
		bytes[i] = pattern(first + i);
}

/* Gives the number of correct bytes before the first wrong one. */
static inline u32 count_pattern(const u8 *bytes, u32 first, u32 size)
{
	u32 count = 0;

	while (count < size && bytes[count] == pattern(first + count))
		count++;
	return count;
}

#endif
