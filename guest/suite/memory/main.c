/* Uses blocks of the user partition. See docs/feature-suite.md#memory
 *
 * The meaning of each function is `documented` in pspsysmem.h of PSPSDK:
 * https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/user/pspsysmem.h
 * The page gives the source of the limits and of the unit. */
#include <pspkernel.h>
#include <pspsysmem.h>
#include "../common/report.h"
#include "pools.h"

PSP_MODULE_INFO("SuiteMemory", PSP_MODULE_USER, 1, 0);

enum {
	BLOCK_CHECKS = 19,
	START = 0x08800000,
	END = 0x0A000000,
	UNIT = 0x100,
	SMALL = 1,
	SIZE = 0x2345,
	WHOLE_SIZE = 0x2400,
	ALIGNMENT = 0x4000,
	/* PSPSDK does not have this type. The page gives its source. */
	LOW_ALIGNED = 3,
};

static SceUID allocate(int type, u32 size, u32 address)
{
	return sceKernelAllocPartitionMemory(USER_PARTITION, "block", type, size, (void *)address);
}

static u32 head(SceUID block)
{
	return (u32)sceKernelGetBlockHeadAddr(block);
}

static int is_inside(SceUID block, u32 size)
{
	return head(block) >= START && head(block) + size <= END;
}

static void examine_ends(void)
{
	u32 all = sceKernelTotalFreeMemSize();
	SceUID low = allocate(PSP_SMEM_Low, SIZE, 0), high = allocate(PSP_SMEM_High, SIZE, 0);
	SceUID second_low, second_high;

	check("low-block", 1, low >= 0 && is_inside(low, SIZE));
	check("high-block", 1, high >= 0 && is_inside(high, SIZE));
	check("free-size", all - 2 * WHOLE_SIZE, sceKernelTotalFreeMemSize());
	second_low = allocate(PSP_SMEM_Low, SIZE, 0);
	second_high = allocate(PSP_SMEM_High, SIZE, 0);
	check("low-grows-up", 1, head(second_low) >= head(low) + SIZE);
	check("high-grows-down", 1, head(second_high) + SIZE <= head(high));
	check("low-below-high", 1, head(second_low) + SIZE <= head(second_high));
	measure("low-address", head(low));
	measure("high-address", head(high));
	check("free", 1, sceKernelFreePartitionMemory(low) >= 0);
	sceKernelFreePartitionMemory(high);
	sceKernelFreePartitionMemory(second_low);
	sceKernelFreePartitionMemory(second_high);
	check("free-size-after", all, sceKernelTotalFreeMemSize());
	check("free-again", 1, sceKernelFreePartitionMemory(low) < 0);
}

static void examine_unit(void)
{
	u32 all = sceKernelTotalFreeMemSize();
	SceUID block = allocate(PSP_SMEM_Low, SMALL, 0);

	check("unit-size", UNIT, all - sceKernelTotalFreeMemSize());
	check("unit-address", 0, head(block) % UNIT);
	sceKernelFreePartitionMemory(block);
}

/* The block of the first step shows an address that is free after it. */
static void examine_address(void)
{
	SceUID block = allocate(PSP_SMEM_High, SIZE, 0), other;
	u32 address = head(block);

	sceKernelFreePartitionMemory(block);
	block = allocate(PSP_SMEM_Addr, SIZE, address);
	check("fixed-address", address, head(block));
	other = allocate(PSP_SMEM_Addr, SIZE, address);
	check("address-in-use", 1, other < 0);
	measure("address-in-use-error", other);
	sceKernelFreePartitionMemory(block);
	block = allocate(LOW_ALIGNED, SIZE, ALIGNMENT);
	measure("aligned-block", block < 0 ? (u32)block : head(block) % ALIGNMENT);
	sceKernelFreePartitionMemory(block);
}

/* Each word contains its address, so two addresses for one word give an error. */
static u32 count_words(u32 *words, u32 count)
{
	u32 correct = 0;

	for (u32 i = 0; i < count; i++)
		words[i] = (u32)&words[i];
	for (u32 i = 0; i < count; i++)
		correct += words[i] == (u32)&words[i];
	return correct;
}

static void examine_largest(void)
{
	u32 size = sceKernelMaxFreeMemSize(), all = sceKernelTotalFreeMemSize();
	SceUID block;

	measure("largest-size", size);
	measure("total-size", all);
	check("largest-in-total", 1, size <= all);
	check("total-in-partition", 1, all < END - START);
	block = allocate(PSP_SMEM_Low, size + UNIT, 0);
	check("too-large", 1, block < 0);
	measure("too-large-error", block);
	block = allocate(PSP_SMEM_Low, size, 0);
	check("largest-block", 1, block >= 0 && is_inside(block, size));
	if (block >= 0)
		check("largest-data", size / 4, count_words((u32 *)head(block), size / 4));
	sceKernelFreePartitionMemory(block);
	check("largest-again", size, sceKernelMaxFreeMemSize());
}

static void examine(void)
{
	examine_ends();
	examine_unit();
	examine_address();
	examine_largest();
	examine_fixed_pool();
	examine_variable_pool();
}

START_PROGRAM("memory", BLOCK_CHECKS + POOL_CHECKS, examine)
