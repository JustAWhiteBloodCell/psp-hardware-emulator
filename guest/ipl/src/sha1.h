/* SHA-1 without KIRK. After a sleep, the main memory has no free buffer for KIRK.
 * See docs/own-ipl.md#plan-for-the-return-from-sleep */
#ifndef SHA1_H
#define SHA1_H

#include <stdint.h>

enum { SHA1_WORDS = 5, SHA1_MOST_BYTES = 55 };

/* Only for data that fits in one block, thus a maximum of SHA1_MOST_BYTES.
 * Each word has the low byte first, as the kernel reads it. */
void sha1_short(uint32_t words[SHA1_WORDS], const void *data, uint32_t size);

#endif
