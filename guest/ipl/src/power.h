/* The work with syscon before the kernel. See docs/own-ipl.md#power */
#ifndef POWER_H
#define POWER_H

enum start { START_REFUSED, START_COLD, START_AFTER_SLEEP };

/* Writes a line for the cause if it gives START_REFUSED. */
enum start power_start(void);

#endif
