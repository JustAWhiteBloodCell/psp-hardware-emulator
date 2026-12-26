/* One function for each instruction, because the instruction word is a constant. It does the same steps
 * as tools/vfpu_record/sections.c, which made the recording. */
#include "lines.h"

/* A lane that an instruction does not write keeps its number from this table: 100 to 400. */
static const u32 before[4] __attribute__((aligned(16))) = {
	0x42C80000, 0x43480000, 0x43960000, 0x43C80000,
};

#define PREFIX_S 0xDC000000
#define PREFIX_T 0xDD000000
#define PREFIX_D 0xDE000000

/* The pauses let the condition bits arrive before the instruction. */
#define RUN(id, word, S, T, D, condition) \
	static void run_##id(const u32 *operands, u32 *results) \
	{ \
		__asm__ volatile( \
			".set push\n .set noreorder\n" \
			"lv.q C000,  0(%0)\n lv.q C010, 16(%0)\n" \
			"lv.q C020, 32(%0)\n lv.q C030, 48(%0)\n" \
			"lv.q C100, 64(%0)\n lv.q C110, 80(%0)\n" \
			"lv.q C120, 96(%0)\n lv.q C130, 112(%0)\n" \
			"lv.q C200, 0(%2)\n lv.q C210, 0(%2)\n" \
			"lv.q C220, 0(%2)\n lv.q C230, 0(%2)\n" \
			"mtvc %3, $131\n vnop\n vnop\n vnop\n vnop\n" \
			".word %4\n .word %5\n .word %6\n .word %7\n" \
			"sv.q C200,  0(%1)\n sv.q C210, 16(%1)\n" \
			"sv.q C220, 32(%1)\n sv.q C230, 48(%1)\n" \
			".set pop\n" \
			: : "r"(operands), "r"(results), "r"(before), "r"(condition), \
			"i"(PREFIX_S | (S)), "i"(PREFIX_T | (T)), "i"(PREFIX_D | (D)), "i"(word) \
			: "memory"); \
	}
#define GROUP(...)
#define LINE(...)
#include "lines.def"
#undef RUN
#undef GROUP
#undef LINE

#define RUN(...)
#define GROUP(...)
#define LINE(id, base, mask, index, operands, ...) \
	{run_##id, base, mask, index, operands, sizeof((u32[]){__VA_ARGS__}) / sizeof(u32), \
	 (const u32[]){__VA_ARGS__}},
const struct line lines[] = {
#include "lines.def"
};
#undef GROUP
#undef LINE

#define GROUP(name, first, count) {name, first, count},
#define LINE(...)
const struct group groups[] = {
#include "lines.def"
};

const int group_count = sizeof(groups) / sizeof(groups[0]);
