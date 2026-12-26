/* The groups of cases. cases.def has their contents. */
#ifndef CASES_H
#define CASES_H

#include <stdint.h>
#include "state.h"

#define MOST_CHANGES 12

/* A word of the first state that is different from the usual one. */
struct change {
    uint8_t place_and_1; /* 0 is the end of the list. */
    uint32_t value;
};

struct one_case {
    uint32_t code[CODE_WORDS];
    struct change changes[MOST_CHANGES];
};

struct group {
    char name[16];
    uint32_t kind, count;
    const struct one_case *cases;
};

extern const struct group groups[];
extern const int group_count;

#endif
