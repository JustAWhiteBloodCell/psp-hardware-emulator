// Change some bits of a register, and keep the others.
#ifndef BITS_H
#define BITS_H

#include "hw.h"

static inline void set_bits(uint32_t address, uint32_t bits) {
    hw_write(address, hw_read(address) | bits);
}

static inline void clear_bits(uint32_t address, uint32_t bits) {
    hw_write(address, hw_read(address) & ~bits);
}

#endif
