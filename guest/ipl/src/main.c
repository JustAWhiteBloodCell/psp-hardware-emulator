/* Our own IPL. See docs/own-ipl.md */
#include "blocks.h"
#include "files.h"
#include "kernel.h"
#include "kirk.h"
#include "memory.h"
#include "nand.h"
#include "power.h"
#include "resume.h"
#include "text.h"

#define MAIN_MEMORY 0xA8000000
enum { MAIN_SIZE = 32 << 20, MEMORY_STEP = 64 << 10 };

static bool memory_operates(void)
{
	for (uint32_t at = 0; at < MAIN_SIZE; at += MEMORY_STEP)
		*(volatile uint32_t *)(MAIN_MEMORY + at) = ~at;
	for (uint32_t at = 0; at < MAIN_SIZE; at += MEMORY_STEP)
		if (*(volatile uint32_t *)(MAIN_MEMORY + at) != ~at)
			return false;
	return true;
}

static bool open_flash(struct volume *volume)
{
	nand_start();
	text_write("logical blocks: ");
	text_write_hex(blocks_find());
	text_write("\n");
	if (volume_open(volume))
		return true;
	text_write("flash0: ERROR\n");
	return false;
}

void ipl_main(void)
{
	struct file_list list;
	struct volume volume;
	enum start start;

	text_start();
	text_write("own IPL\n");
	memory_start();
	start = power_start();
	if (start == START_AFTER_SLEEP)
		resume_kernel();
	/* The main memory has the data of the kernel after a sleep, also after an error. */
	if (start != START_COLD)
		return;
	if (!memory_operates()) {
		text_write("main memory: ERROR\n");
		return;
	}
	text_write("main memory: ok\n");
	kirk_start();
	if (!open_flash(&volume) || !files_read(&volume, &list))
		return;
	text_write("files: ");
	text_write_hex(list.count);
	text_write("\n");
	kernel_start(&list);
}
