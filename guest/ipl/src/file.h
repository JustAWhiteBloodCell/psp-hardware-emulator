/* Reads a file of flash0. */
#ifndef FILE_H
#define FILE_H

#include "volume.h"

struct file {
	uint32_t cluster, size;
};

/* The path has the form "kd/NAME". */
bool file_find(const struct volume *volume, const char *path, struct file *file);
bool file_read(const struct volume *volume, const struct file *file, void *data);

#endif
