/* The names in a folder. See docs/formats/nand-image.md#file-names */
#ifndef NAMES_H
#define NAMES_H

#include <stdbool.h>
#include <stdint.h>

enum { LONGEST_NAME = 255, FOLDER_ENTRY_SIZE = 32 };

/* The parts of a long name come before the entry of the file, and the last part is first. */
struct long_name {
	char text[LONGEST_NAME + 1];
	/* The number of the newest part. It goes down to 1. */
	uint8_t number;
	uint8_t checksum;
	bool is_used;
};

bool names_is_part(const uint8_t *entry);
void names_add_part(struct long_name *name, const uint8_t *entry);
bool names_is_equal(const struct long_name *name, const uint8_t *entry, const char *wanted,
                    uint32_t size);

#endif
