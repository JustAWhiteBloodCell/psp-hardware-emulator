#ifndef BOOT_H
#define BOOT_H

#include <stdint.h>

// Starts the IPL. Returns only with an error code.
uint32_t boot(void);

#endif
