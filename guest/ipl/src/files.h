/* Reads the files for the kernel. See docs/hardware/ipl-handover.md#structure-3-files */
#ifndef FILES_H
#define FILES_H

#include "volume.h"

struct listed_file {
	uint32_t name, address, size, load_address, kind, zero[3];
};

struct file_list {
	uint32_t count;
	struct listed_file *files;
};

/* Reads each file of kd/pspbtcnf.txt into the memory. Writes a line for an error. */
bool files_read(const struct volume *volume, struct file_list *list);

/* Decrypts a file in its place, and writes a line for an error. */
bool files_decrypt(struct listed_file *file);

#endif
