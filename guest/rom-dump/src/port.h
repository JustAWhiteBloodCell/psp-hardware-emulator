/* The hardware that guest/ipl/src/hw.h does not have. The tests on the host replace port.c. */
#ifndef PORT_H
#define PORT_H

#include <stdint.h>

uint32_t port_read_16(uint32_t physical_address);
void port_write_16(uint32_t physical_address, uint32_t value);
/* The cycles of the CPU. See docs/hardware/cpu.md#timer */
uint32_t port_ticks(void);

#endif
