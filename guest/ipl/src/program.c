#include "program.h"

#include "address.h"
#include "bytes.h"
#include "elf.h"
#include "relocate.h"

static bool load_segments(const uint8_t *file, struct program *program)
{
	const struct elf_header *header = (const void *)file;
	const struct elf_segment *segment = (const void *)(file + header->segments);

	if (header->segment_count > MOST_SEGMENTS)
		return false;
	program->segments = header->segment_count;
	for (uint32_t i = 0; i < program->segments; i++, segment++) {
		uint8_t *to = without_cache(program->base + segment->address);

		if (segment->type != ELF_LOADED)
			return false;
		bytes_copy(to, file + segment->offset, segment->file_size);
		memset(to + segment->file_size, 0, segment->memory_size - segment->file_size);
		program->address[i] = program->base + segment->address;
		program->size[i] = segment->file_size;
	}
	return program->segments > 0;
}

static void add_size(const struct elf_section *section, struct program *program)
{
	if (!(section->flags & ELF_IN_MEMORY))
		return;
	if (section->type == ELF_NO_BITS)
		program->zero_size += section->size;
	else if (section->flags & ELF_CAN_WRITE)
		program->data_size += section->size;
	else
		program->code_size += section->size;
}

static bool use_sections(const uint8_t *file, struct program *program)
{
	const struct elf_header *header = (const void *)file;
	const struct elf_section *section = (const void *)(file + header->sections);

	for (uint32_t i = 0; i < header->section_count; i++, section++) {
		add_size(section, program);
		if (section->type == ELF_RELOCATIONS
		    && !relocate((const void *)(file + section->offset),
		                 section->size / sizeof(struct elf_relocation), program))
			return false;
	}
	return true;
}

bool program_load(const uint8_t *file, uint32_t base, struct program *program)
{
	const struct elf_header *header = (const void *)file;
	const struct elf_segment *first = (const void *)(file + header->segments);

	*program = (struct program){.base = base, .entry = base + header->entry};
	if (header->mark != ELF_MARK || !load_segments(file, program) || !use_sections(file, program))
		return false;
	/* The physical address is the place of the information in the file. Bit 31 is a mark. */
	program->information = program->address[0] + (first->physical & 0x7FFFFFFF) - first->offset;
	return true;
}
