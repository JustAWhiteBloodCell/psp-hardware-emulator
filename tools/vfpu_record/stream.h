/* The parts of a file, each one with a checksum at its end. The case recorder also uses it. */
#ifndef STREAM_H
#define STREAM_H

#include <stdint.h>

/* The program has this function. It returns 0 if the Memory Stick refuses the data. */
int write_file(const void *data, uint32_t size);

/* These functions also return 0 if the Memory Stick refuses the data. */
void start_part(void);
int put(const uint32_t *words, uint32_t count);
int end_part(void);

#endif
