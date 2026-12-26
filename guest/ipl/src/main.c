/* Our own IPL. See docs/own-ipl.md */
#include "blocks.h"
#include "file.h"
#include "kirk.h"
#include "memory.h"
#include "module.h"
#include "nand.h"
#include "text.h"

/* The kernel starts at 0x88000000, so the files go above it. */
#define FILE_MEMORY ((uint8_t *)0xA8400000)
#define PROGRAM_MEMORY ((uint8_t *)0xA8800000)
#define MAIN_MEMORY 0xA8000000
enum { MAIN_SIZE = 32 << 20, MEMORY_STEP = 64 << 10 };

static const char *const files[] = {"kd/pspbtcnf.txt", "kd/sysmem.prx", "kd/loadcore.prx"};

static bool memory_operates(void)
{
	for (uint32_t at = 0; at < MAIN_SIZE; at += MEMORY_STEP)
		*(volatile uint32_t *)(MAIN_MEMORY + at) = ~at;
	for (uint32_t at = 0; at < MAIN_SIZE; at += MEMORY_STEP)
		if (*(volatile uint32_t *)(MAIN_MEMORY + at) != ~at)
			return false;
	return true;
}

static void write_number(const char *name, uint32_t value)
{
	text_write(name);
	text_write_hex(value);
}

static void write_result(const char *name, bool is_correct)
{
	text_write(name);
	text_write(is_correct ? ": ok\n" : ": ERROR\n");
}

static uint32_t sum_of(const uint8_t *data, uint32_t size)
{
	uint32_t sum = 0;

	while (size--)
		sum = sum * 31 + *data++;
	return sum;
}

static void show_program(const char *path)
{
	static const char *const errors[] = {
		[MODULE_HAS_NO_TABLE] = ": NO TABLE for this tag. See docs/own-ipl.md#tables\n",
		[MODULE_HAS_WRONG_HASH] = ": ERROR in the header\n",
		[MODULE_HAS_WRONG_KEY] = ": ERROR of the key command\n",
		[MODULE_HAS_WRONG_DATA] = ": ERROR in the data\n",
	};
	uint32_t size;
	enum module_error error = module_decrypt(FILE_MEMORY, PROGRAM_MEMORY, &size);

	if (error == MODULE_HAS_NO_HEADER)
		return;
	text_write(path);
	if (error) {
		text_write(errors[error]);
		return;
	}
	write_number(": program ", size);
	write_number(", sum ", sum_of(PROGRAM_MEMORY, size));
	text_write("\n");
}

static void load_file(const struct volume *volume, const char *path)
{
	struct file file;

	if (!file_find(volume, path, &file) || !file_read(volume, &file, FILE_MEMORY)) {
		write_result(path, false);
		return;
	}
	text_write(path);
	write_number(": size ", file.size);
	write_number(", sum ", sum_of(FILE_MEMORY, file.size));
	text_write("\n");
	show_program(path);
}

static void read_flash(void)
{
	struct volume volume;

	nand_start();
	kirk_start();
	write_number("logical blocks: ", blocks_find());
	text_write("\n");
	if (!volume_open(&volume)) {
		write_result("flash0", false);
		return;
	}
	for (unsigned i = 0; i < sizeof files / sizeof *files; i++)
		load_file(&volume, files[i]);
}

void ipl_main(void)
{
	text_start();
	text_write("own IPL\n");
	memory_start();
	if (!memory_operates()) {
		write_result("main memory", false);
		return;
	}
	write_result("main memory", true);
	read_flash();
	text_write("end\n");
}
