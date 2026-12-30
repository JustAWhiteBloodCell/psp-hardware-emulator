#include "hw.h"

#include "registers.h"

static volatile uint32_t *cpu_pointer(uint32_t address) {
    return (volatile uint32_t *)address;
}

uint32_t hw_read(uint32_t physical_address) {
    return *cpu_pointer(UNCACHED + physical_address);
}

void hw_write(uint32_t physical_address, uint32_t value) {
    *cpu_pointer(UNCACHED + physical_address) = value;
}

uint32_t hw_read16(uint32_t physical_address) {
    return *(volatile uint16_t *)cpu_pointer(UNCACHED + physical_address);
}

void hw_write16(uint32_t physical_address, uint32_t value) {
    *(volatile uint16_t *)cpu_pointer(UNCACHED + physical_address) = value;
}

void hw_store(uint32_t cpu_address, uint32_t value) {
    *cpu_pointer(cpu_address) = value;
}

void hw_delay(uint32_t loops) {
    // The empty instruction stops the compiler from the removal of this loop.
    while (loops--) __asm__ volatile("nop");
}

void hw_sync(void) {
    __asm__ volatile("sync" ::: "memory");
}
