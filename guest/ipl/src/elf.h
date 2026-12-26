/* The headers of an ELF file. See docs/formats/psp-module.md#program */
#ifndef ELF_H
#define ELF_H

#include <stdint.h>

#define ELF_MARK 0x464C457F
#define ELF_RELOCATIONS 0x700000A0
enum { ELF_LOADED = 1, ELF_NO_BITS = 8 };
enum { ELF_CAN_WRITE = 1, ELF_IN_MEMORY = 2 };

struct elf_header {
	uint32_t mark, other[3];
	uint16_t type, machine;
	uint32_t version, entry, segments, sections, flags;
	uint16_t header_size, segment_size, segment_count, section_size, section_count, names;
};

struct elf_segment {
	uint32_t type, offset, address, physical, file_size, memory_size, flags, alignment;
};

struct elf_section {
	uint32_t name, type, flags, address, offset, size, link, info, alignment, entry_size;
};

struct elf_relocation {
	uint32_t offset;
	uint8_t type, segment_of_place, segment_of_target, unused;
};

#endif
