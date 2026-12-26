/* The structures for the kernel. See docs/hardware/ipl-handover.md
 * The numbers in the names are offsets, if the function of the field is unknown. */
#ifndef HANDOVER_H
#define HANDOVER_H

#include <stdint.h>

struct memory_area {
	uint32_t address, size;
};

/* Structure 1. */
struct memory_setup {
	uint32_t unused;
	struct memory_area all, kernel, second, third, user, fifth;
	uint32_t value_34, value_38, options[2];
	uint32_t reserved_count, reserved;
	uint32_t print, loadcore_size, loadcore_setup;
};

/* Structure 2. sysmem writes the fields with (S). */
struct loadcore_setup {
	uint32_t value_00, sysmem_fields[9];
	uint32_t load_address; /* (S) */
	uint32_t value_2c[5];
	uint32_t imports, imports_size;
	uint32_t stack_end; /* (S) */
	uint32_t sysmem, loadcore;
	uint32_t value_54[4];
	uint32_t decrypt;
	uint32_t zero[6];
};

/* The description of a module that already operates. */
struct description {
	uint32_t zero_00[9];
	uint32_t code, entry;
	uint32_t zero_2c[2];
	uint32_t code_size, data_size, zero_size;
	uint32_t zero_40[4];
	uint32_t information, zero_54, attributes;
	uint32_t zero_5c[10];
	uint32_t segments, address[4], size[4];
	uint32_t zero_a8[6];
};

/* Structure 3. */
struct file_setup {
	struct memory_area all;
	uint32_t started, count, files;
	uint32_t zero_14[2];
	uint32_t reserved_count, reserved;
	uint32_t value_24, value_28;
	uint32_t zero_2c[5];
};

_Static_assert(sizeof(struct memory_setup) == 0x58, "structure 1");
_Static_assert(__builtin_offsetof(struct loadcore_setup, load_address) == 0x28, "structure 2");
_Static_assert(__builtin_offsetof(struct loadcore_setup, stack_end) == 0x48, "structure 2");
_Static_assert(__builtin_offsetof(struct loadcore_setup, decrypt) == 0x64, "structure 2");
_Static_assert(__builtin_offsetof(struct description, information) == 0x50, "description");
_Static_assert(__builtin_offsetof(struct description, segments) == 0x84, "description");
_Static_assert(sizeof(struct description) == 0xC0, "description");
_Static_assert(__builtin_offsetof(struct file_setup, value_24) == 0x24, "structure 3");
_Static_assert(sizeof(struct file_setup) == 0x40, "structure 3");

#endif
