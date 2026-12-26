#include "relocate.h"

#include "address.h"

enum { NOTHING = 0, WORD = 2, JUMP = 4, HIGH_HALF = 5, LOW_HALF = 6 };
enum { JUMP_FIELD = 0x03FFFFFF, HALF = 0xFFFF };

static bool is_correct(const struct elf_relocation *item, const struct program *program)
{
	return item->segment_of_place < program->segments
	       && item->segment_of_target < program->segments && item->offset % 4 == 0;
}

static uint32_t *place(const struct elf_relocation *item, const struct program *program)
{
	return without_cache(program->address[item->segment_of_place] + item->offset);
}

/* The low half has a sign, so the high half needs the next low half. */
static bool change_high_half(const struct elf_relocation *item, const struct elf_relocation *end,
                             const struct program *program, uint32_t target)
{
	uint32_t *word = place(item, program), address;

	do {
		if (++item == end)
			return false;
	} while (item->type != LOW_HALF);
	if (!is_correct(item, program))
		return false;
	address = (*word << 16) + (int16_t)*place(item, program) + target;
	*word = (*word & ~(uint32_t)HALF) | ((address + 0x8000) >> 16);
	return true;
}

static bool change(const struct elf_relocation *item, const struct elf_relocation *end,
                   const struct program *program)
{
	uint32_t target = program->address[item->segment_of_target], *word = place(item, program);

	switch (item->type) {
	case NOTHING:
		return true;
	case WORD:
		*word += target;
		return true;
	case JUMP:
		*word = (*word & ~(uint32_t)JUMP_FIELD) | ((*word + target / 4) & JUMP_FIELD);
		return true;
	case HIGH_HALF:
		return change_high_half(item, end, program, target);
	case LOW_HALF:
		*word = (*word & ~(uint32_t)HALF) | ((*word + target) & HALF);
		return true;
	}
	return false;
}

bool relocate(const struct elf_relocation *list, uint32_t count, const struct program *program)
{
	const struct elf_relocation *end = list + count;

	for (const struct elf_relocation *item = list; item < end; item++)
		if (!is_correct(item, program) || !change(item, end, program))
			return false;
	return true;
}
