/* Runs the sections and writes the file. It has no PSP functions, except "write_file". */
#ifndef RECORD_H
#define RECORD_H

#include <stdint.h>
#include "sections.h"

/* Returns 0 if the Memory Stick refuses the data. */
int write_file(const void *data, uint32_t size);

#define SHORT_COUNT 16
#define FULL_COUNT 0xFFFFFFFF

int write_start(uint32_t firmware);
/* Calculates only the first "most" results of the section. */
int write_section(const struct section *section, uint32_t most);
int write_end(void);

#endif
