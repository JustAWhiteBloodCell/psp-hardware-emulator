/* Runs the sections and writes the file. It has no PSP functions, except "write_file". */
#ifndef RECORD_H
#define RECORD_H

#include <stdint.h>
#include "sections.h"

/* Returns 0 if the Memory Stick refuses the data. */
int write_file(const void *data, uint32_t size);

int write_start(uint32_t firmware);
int write_section(const struct section *section);
int write_end(void);

#endif
