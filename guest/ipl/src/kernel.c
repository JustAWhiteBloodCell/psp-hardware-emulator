#include "kernel.h"

#include "address.h"
#include "bytes.h"
#include "cache.h"
#include "handover.h"
#include "hw.h"
#include "module.h"
#include "program.h"
#include "registers.h"
#include "text.h"

#define MEMORY 0x88000000
#define FILE_SETUP 0x89F80000
/* The structures and the stack are at the end of the area of the IPL. */
#define SETUP 0x887FE000
#define STACK 0x887FFDC0
enum { MEMORY_SIZE = 32 << 20, STACK_SPACE = 64, ALREADY_STARTED = 2 };

struct setups {
	struct memory_setup memory;
	struct loadcore_setup loadcore;
	struct description sysmem_module, loadcore_module;
	uint32_t arguments[2];
};

/* loadcore calls this. The addresses have a cache. The result is 0 if the file is correct. */
static int decrypt_for_loadcore(uint32_t file, uint32_t size, uint32_t *result_size)
{
	uint8_t *data = without_cache(file);
	uint32_t new_size;
	int error;

	(void)size;
	cache_empty();
	error = module_decrypt(data, data, &new_size);
	if (!error)
		*result_size = new_size;
	return error;
}

/* See docs/hardware/ipl-handover.md#state-of-the-hardware */
static void set_hardware(void)
{
	hw_set(BUS_CLOCK_ENABLE, 0x708E);
	hw_set(DEVICE_CLOCK_ENABLE, 0x00A00201);
	hw_set(IO_ENABLE, 0x01080202);
	hw_write(DEVICE_RESET, 0);
	hw_write(GPIO_OUTPUT_ENABLE, 0x0D);
	hw_write(GPIO_INPUT_ENABLE, 0x10);
}

static bool load(struct listed_file *file, uint32_t base, struct program *program)
{
	if (!files_decrypt(file))
		return false;
	if (program_load(without_cache(file->address), base, program))
		return true;
	text_write(without_cache(file->name));
	text_write(": ERROR, this program has an unknown form\n");
	return false;
}

static void describe(const struct program *program, struct description *to)
{
	const struct module_information *information = without_cache(program->information);

	*to = (struct description){
		.code = program->base, .entry = program->entry,
		.code_size = program->code_size, .data_size = program->data_size,
		.zero_size = program->zero_size, .information = program->information,
		.attributes = information->attributes, .segments = program->segments,
	};
	bytes_copy(to->address, program->address, sizeof to->address);
	bytes_copy(to->size, program->size, sizeof to->size);
}

static bool start_sysmem(struct listed_file *file, uint32_t loadcore_size, struct setups *setups)
{
	struct program program;

	file->load_address = MEMORY;
	if (!load(file, MEMORY, &program))
		return false;
	describe(&program, &setups->sysmem_module);
	setups->memory = (struct memory_setup){
		.all = {MEMORY, MEMORY_SIZE}, .kernel = {MEMORY, 0x00300000},
		.second = {0x88300000, 0x00100000}, .third = {0x08400000, 0x00400000},
		.user = {0x08800000, 0x01800000}, .value_34 = 3, .value_38 = 6,
		.print = (uint32_t)(uintptr_t)text_put, .loadcore_size = loadcore_size,
		.loadcore_setup = with_cache(&setups->loadcore),
	};
	cache_empty();
	if (program_call(program.entry, 4, with_cache(&setups->memory), STACK)) {
		text_write("sysmem: ERROR, it did not start\n");
		return false;
	}
	cache_empty();
	return true;
}

static void set_files(const struct file_list *list)
{
	struct file_setup *setup = without_cache(FILE_SETUP);

	*setup = (struct file_setup){
		.all = {MEMORY, MEMORY_SIZE}, .started = ALREADY_STARTED, .count = list->count,
		.files = with_cache(list->files), .value_24 = 0xFFFFFFFF, .value_28 = 0xFFFFFFFF,
	};
}

static void start_loadcore(struct listed_file *file, struct setups *setups)
{
	struct loadcore_setup *setup = &setups->loadcore;
	const struct module_information *information;
	struct program program;

	if (!load(file, setup->load_address, &program))
		return;
	describe(&program, &setups->loadcore_module);
	information = without_cache(program.information);
	setup->imports = information->imports;
	setup->imports_size = information->imports_end - information->imports;
	setup->sysmem = with_cache(&setups->sysmem_module);
	setup->loadcore = with_cache(&setups->loadcore_module);
	setup->decrypt = (uint32_t)(uintptr_t)decrypt_for_loadcore;
	setups->arguments[0] = FILE_SETUP;
	setups->arguments[1] = with_cache(setup);
	cache_empty();
	program_call(program.entry, sizeof setups->arguments, with_cache(setups->arguments),
	             setup->stack_end - STACK_SPACE);
	text_write("loadcore: ERROR, it returned\n");
}

void kernel_start(struct file_list *list)
{
	struct setups *setups = without_cache(SETUP);

	memset(setups, 0, sizeof *setups);
	set_hardware();
	set_files(list);
	if (start_sysmem(&list->files[0], list->files[1].size, setups))
		start_loadcore(&list->files[1], setups);
}
