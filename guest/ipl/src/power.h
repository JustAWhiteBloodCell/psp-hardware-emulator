/* The work with syscon before the kernel. See docs/own-ipl.md#power */
#ifndef POWER_H
#define POWER_H

#include <stdbool.h>

/* Gives false for a start that this IPL cannot do, and writes a line for the cause. */
bool power_start(void);

#endif
