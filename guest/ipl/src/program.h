/* Puts a decrypted module into the memory. See docs/formats/psp-module.md#program */
#ifndef PROGRAM_H
#define PROGRAM_H

#include <stdbool.h>
#include <stdint.h>

enum { MOST_SEGMENTS = 4 };

struct program {
	uint32_t base, entry, information;
	/* The sizes of the sections, without the space between them. */
	uint32_t code_size, data_size, zero_size;
	uint32_t segments, address[MOST_SEGMENTS], size[MOST_SEGMENTS];
};

/* The start of a module, in its first segment. All addresses are absolute after the load. */
struct module_information {
	uint16_t attributes;
	uint8_t version[2];
	char name[28];
	uint32_t global_pointer, exports, exports_end, imports, imports_end;
};

/* The file has no cache. Gives false for a file that this code does not know. */
bool program_load(const uint8_t *file, uint32_t base, struct program *program);
uint32_t program_call(uint32_t entry, uint32_t size, uint32_t arguments, uint32_t stack);

#endif
