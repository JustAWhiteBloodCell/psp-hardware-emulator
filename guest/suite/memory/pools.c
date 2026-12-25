/* Uses pools with blocks of one size, and with blocks of different sizes.
 *
 * All expected values are `documented` in the headers of PSPSDK: pspthreadman.h for the
 * functions and pspkerror.h for the errors.
 * https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/user/pspthreadman.h */
#include "pools.h"

#include <pspkerror.h>
#include <pspkernel.h>
#include "../common/report.h"

enum {
	BLOCKS = 3,
	BLOCK_SIZE = 64,
	POOL_SIZE = 0x1000,
	PART_SIZE = 0x300,
	STACK = 0x1000,
	/* The thread that waits runs before the thread of the checks. */
	HIGH = 0x18,
	SHORT = 2000,
	PATTERN = 0x5A000000,
};

static struct {
	SceUID pool;
	int (*allocate)(void **data);
	void *data;
	int result;
} waiting;

static int take_fixed(void **data)
{
	return sceKernelAllocateFpl(waiting.pool, data, 0);
}

static int take_variable(void **data)
{
	return sceKernelAllocateVpl(waiting.pool, PART_SIZE, data, 0);
}

static int wait_for_block(SceSize size, void *argument)
{
	(void)size, (void)argument;
	waiting.result = waiting.allocate(&waiting.data);
	return 0;
}

static SceUID start_wait(SceUID pool, int (*allocate)(void **data))
{
	SceUID thread = sceKernelCreateThread("waits", wait_for_block, HIGH, STACK, PSP_THREAD_ATTR_USER, 0);

	waiting.pool = pool;
	waiting.allocate = allocate;
	waiting.data = 0;
	waiting.result = 1;
	sceKernelStartThread(thread, 0, 0);
	return thread;
}

static void finish(SceUID thread)
{
	sceKernelWaitThreadEnd(thread, 0);
	sceKernelDeleteThread(thread);
}

static int free_blocks(SceUID pool)
{
	SceKernelFplInfo info = {.size = sizeof info};

	sceKernelReferFplStatus(pool, &info);
	return info.freeBlocks;
}

/* Writes all blocks and then reads them, so two blocks at one place give an error. */
static int count_blocks(u32 *const *blocks, int count, u32 words)
{
	int correct = 0;

	for (int i = 0; i < count; i++)
		for (u32 at = 0; at < words; at++)
			blocks[i][at] = PATTERN + i * words + at;
	for (int i = 0; i < count; i++)
		for (u32 at = 0; at < words; at++)
			correct += blocks[i][at] == PATTERN + i * words + at;
	return correct;
}

static void examine_fixed_status(SceUID pool)
{
	SceKernelFplInfo info = {.size = sizeof info};

	check("fixed-status", 0, sceKernelReferFplStatus(pool, &info));
	check("fixed-block-size", BLOCK_SIZE, info.blockSize);
	check("fixed-blocks", BLOCKS, info.numBlocks);
	check("fixed-free", BLOCKS, info.freeBlocks);
}

static void examine_fixed_wait(SceUID pool, void *block)
{
	SceUID thread = start_wait(pool, take_fixed);
	int threads = 0;

	check("fixed-waits", 1, waiting.result);
	sceKernelFreeFpl(pool, block);
	finish(thread);
	check("fixed-wake-up", (u32)block, waiting.result ? 0 : (u32)waiting.data);
	thread = start_wait(pool, take_fixed);
	sceKernelCancelFpl(pool, &threads);
	finish(thread);
	check("fixed-cancel", SCE_KERNEL_ERROR_WAIT_CANCEL, waiting.result);
	check("fixed-cancel-threads", 1, threads);
}

void examine_fixed_pool(void)
{
	SceUID pool = sceKernelCreateFpl("fixed", USER_PARTITION, 0, BLOCK_SIZE, BLOCKS, 0);
	SceUInt timeout = SHORT;
	void *blocks[BLOCKS] = {0}, *more = 0;
	int result = 0;

	examine_fixed_status(pool);
	for (int i = 0; i < BLOCKS; i++)
		result |= sceKernelTryAllocateFpl(pool, &blocks[i]);
	check("fixed-allocate", 0, result);
	if (result)
		return;
	check("fixed-data", BLOCKS * BLOCK_SIZE / 4, count_blocks((u32 **)blocks, BLOCKS, BLOCK_SIZE / 4));
	result = sceKernelTryAllocateFpl(pool, &more);
	check("fixed-empty", 1, result < 0);
	measure("fixed-empty-error", result);
	check("fixed-timeout", SCE_KERNEL_ERROR_WAIT_TIMEOUT, sceKernelAllocateFpl(pool, &more, &timeout));
	examine_fixed_wait(pool, blocks[1]);
	for (int i = 0; i < BLOCKS; i++)
		sceKernelFreeFpl(pool, blocks[i]);
	check("fixed-free-after", BLOCKS, free_blocks(pool));
	check("fixed-delete", 0, sceKernelDeleteFpl(pool));
}

static int free_size(SceUID pool)
{
	SceKernelVplInfo info = {.size = sizeof info};

	sceKernelReferVplStatus(pool, &info);
	return info.freeSize;
}

static void examine_variable_wait(SceUID pool, void *block)
{
	SceUID thread = start_wait(pool, take_variable);

	check("variable-waits", 1, waiting.result);
	sceKernelFreeVpl(pool, block);
	finish(thread);
	check("variable-wake-up", 0, waiting.result);
	sceKernelFreeVpl(pool, waiting.data);
}

void examine_variable_pool(void)
{
	SceUID pool = sceKernelCreateVpl("variable", USER_PARTITION, 0, POOL_SIZE, 0);
	SceUInt timeout = SHORT;
	void *blocks[POOL_SIZE / PART_SIZE + 1] = {0}, *more = 0;
	int all = free_size(pool), count = 0, result;

	measure("variable-size", all);
	/* The pool cannot hold the last block of the table. */
	while ((result = sceKernelTryAllocateVpl(pool, PART_SIZE, &blocks[count])) == 0)
		count++;
	measure("variable-blocks", count);
	check("variable-allocate", 1, count >= 2);
	if (count < 2)
		return;
	check("variable-data", count * PART_SIZE / 4, count_blocks((u32 **)blocks, count, PART_SIZE / 4));
	measure("variable-full-error", result);
	check("variable-free-size", 1, free_size(pool) <= all - count * PART_SIZE);
	check("variable-too-large", 1, sceKernelTryAllocateVpl(pool, POOL_SIZE, &more) < 0);
	check("variable-timeout", SCE_KERNEL_ERROR_WAIT_TIMEOUT,
	      sceKernelAllocateVpl(pool, PART_SIZE, &more, &timeout));
	examine_variable_wait(pool, blocks[0]);
	for (int i = 1; i < count; i++)
		sceKernelFreeVpl(pool, blocks[i]);
	check("variable-free-after", all, free_size(pool));
	check("variable-delete", 0, sceKernelDeleteVpl(pool));
}
