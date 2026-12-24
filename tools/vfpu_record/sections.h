/* The list of the sections in the file. See README.md#file-format. */
#ifndef SECTIONS_H
#define SECTIONS_H

#include <stdint.h>

#define MOST_INPUTS 32
#define MOST_OUTPUTS 16
#define CASE_COUNT 48

enum kind { SPREAD, FIXED, RANDOM, CASE };

/* The file contains this structure without a change. */
struct header {
    char name[16];
    uint32_t word, kind, base, step, count, inputs, outputs;
    uint32_t prefix_s, prefix_t, prefix_d, condition;
};

struct section {
    struct header header;
    void (*run)(const uint32_t *operands, uint32_t *results);
};

extern const struct section sections[];
extern const int section_count;

#endif
