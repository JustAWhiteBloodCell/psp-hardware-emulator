/* The second module. Each value of the answer needs a different type of relocation. */
#include <pspkernel.h>
#include "part.h"

PSP_MODULE_INFO("SuitePart", PSP_MODULE_USER, 1, 0);

static int add(int first, int second);

/* The loader must correct the words of these two variables. */
static u32 word = PART_WORD;
static u32 *volatile word_pointer = &word;
static int (*volatile const table[])(int, int) = {0, add};
static volatile u32 empty[64];
static volatile u32 starts;

static __attribute__((noinline)) int add(int first, int second)
{
	return first + second;
}

static u32 sum_of_empty(void)
{
	u32 sum = 0;

	for (int i = 0; i < 64; i++)
		sum |= empty[i];
	return sum;
}

int module_start(SceSize size, struct request *request)
{
	struct answer *answer = request->answer;

	(void)size;
	starts++;
	answer->argument = request->word;
	answer->direct_call = add(3, 4);
	answer->table_call = table[1](5, 2);
	answer->pointer = *word_pointer;
	answer->same_address = word_pointer == &word;
	answer->empty_data = sum_of_empty();
	answer->starts = starts;
	answer->address = (u32)&word;
	empty[0] = 1;
	return 0;
}

int module_stop(SceSize size, struct request *request)
{
	(void)size;
	request->answer->stop = PART_STOPPED;
	return 0;
}
