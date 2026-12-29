/* The sectors that tools/rom_dump_stick.py made. See docs/rom-dump.md#form-of-the-dump */
#ifndef AREA_H
#define AREA_H

#include <stdint.h>

/* The first sector is the report, and each other sector has a part of a copy. */
enum { PART_WORDS = 64, AREA_PARTS = 32 };
enum area_state { AREA_INCOMPLETE = 0, AREA_COMPLETE = 1 };

/* Each function gives 0 or an error of dump.h. This one reads all sectors, and writes nothing. */
int area_open(void);
/* Starts a run with a new number. The report has this error. */
int area_start(uint32_t error);
/* Writes one sector and reads it again. */
int area_write_part(uint32_t part, const uint32_t *data);
int area_report(enum area_state state, uint32_t error);

#endif
