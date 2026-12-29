/* Finds the sectors of one file of the stick. It only reads. See docs/rom-dump.md#the-file */
#ifndef FILE_H
#define FILE_H

#include <stdint.h>

/* Gives the sectors of /TM/ROMDUMP/DUMP.BIN. The file must have exactly this number of sectors.
 * The result is 0 or an error of dump.h. */
int file_find(uint32_t *sectors, uint32_t count);

#endif
