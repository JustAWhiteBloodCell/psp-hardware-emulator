/* The logical blocks of the flash file system. See docs/formats/nand-image.md#flash-file-system
 * This code only reads. It never erases a block and never writes one. */
#ifndef BLOCKS_H
#define BLOCKS_H

#include <stdbool.h>
#include <stdint.h>

enum { SECTOR_SIZE = 512 };

/* Finds the physical place of each logical block. Gives the number of blocks that it found. */
int blocks_find(void);
bool blocks_read_sector(uint32_t sector, void *data);

#endif
