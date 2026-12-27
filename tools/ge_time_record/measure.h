/* Measures the cases of one part and writes them. See README.md#file-format */
#ifndef MEASURE_H
#define MEASURE_H

#include <stdint.h>
#include "cases.h"

/* Returns 0 if the GE, the time or the file stops the measurement. */
int measure_part(const struct part *part, uint32_t firmware, uint32_t graphics_memory_size);
/* Finds a part by its name, or gives 0. */
const struct part *find_part(const char *name);
/* The program can show the name of the case. */
void show_case(const char *name);

#endif
