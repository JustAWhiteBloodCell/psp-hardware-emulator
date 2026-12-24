/* Writes the sections of the file. See README.md#file-format. */
#ifndef FILE_H
#define FILE_H

#include <stdint.h>

int file_start(void);
/* A record is a group of words. */
int section_start(const char *name, uint32_t records, uint32_t words);
int section_words(const uint32_t *words, uint32_t count);
int section_end(void);
int file_end(void);

#endif
