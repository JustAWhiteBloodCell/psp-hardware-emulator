/* The tables for the headers of the modules. See docs/own-ipl.md#tables
 * This program has none. The tool for the image can put them into the memory. */
#ifndef TABLES_H
#define TABLES_H

#include <stdint.h>

enum { TABLE_SIZE = 0x90 };

struct table {
	uint32_t tag, key;
	uint8_t data[TABLE_SIZE];
};

/* Gives 0 if there is no table for this tag. */
const struct table *tables_find(uint32_t tag);

#endif
