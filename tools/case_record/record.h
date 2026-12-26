/* Runs the cases and writes the file. It has no PSP functions, except those of the program. */
#ifndef RECORD_H
#define RECORD_H

#include "cases.h"

/* The program has this function. The code has two more words, which go back to the caller.
 * "memory" is the address for $6. The function does not read or write MEMORY of a state. */
void run_case(const uint32_t *before, uint32_t *after, const uint32_t *code, uint32_t kind,
              uint32_t *memory);

/* The program has this function. The CPU then finds the new instructions. */
void use_new_code(void);

/* These functions return 0 if the Memory Stick refuses the data. */
int write_start(uint32_t firmware);
int write_group(const struct group *group);
int write_end(void);

#endif
