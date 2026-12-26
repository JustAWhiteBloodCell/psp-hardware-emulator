#include "kernel.h"

MODULE("invented_loadcore");

/* With this data, some addresses have a low half with bit 15. */
static const byte space[0x8000] = {1};
static const char end[] = "loadcore: end\n";

typedef int (*decrypt_function)(void *file, word size, word *result_size);

static void write_module(const char *name, const word *module)
{
	static const byte fields[] = {0x24, 0x28, 0x34, 0x38, 0x3C, 0x58, 0x84,
	                              0x88, 0x8C, 0x98, 0x9C};
	const struct information *own = (const void *)module[0x50 / 4];

	write_text(name);
	write_text(own->name);
	for (word i = 0; i < sizeof fields; i++)
		write_word(" ", module[fields[i] / 4]);
	write_text("\n");
}

static void write_file(const char *text, const word *file)
{
	write_text(text);
	write_text((const char *)file[0]);
	write_word(" kind ", file[4]);
	write_word(" size ", file[2]);
	write_word(" sum ", sum_of((const byte *)file[1], file[2]));
	write_text(file[1] % 64 ? " place ERROR\n" : "\n");
}

int module_start(word size, word *const *arguments)
{
	const word *files = arguments[0], *setup = arguments[1];
	word *file = (word *)files[4], local;

	write_word("loadcore: size ", size);
	write_word(", stack ", ((word)&local + 0xFFF) & ~0xFFFu);
	write_text((const word *)setup[0x40 / 4] == table && setup[0x44 / 4] == sizeof table
	           && table[0] == 0x12345678 ? ", imports ok\n" : ", imports ERROR\n");
	write_module("first: ", (const word *)setup[0x4C / 4]);
	write_module("second: ", (const word *)setup[0x50 / 4]);
	write_word("setup: ", files[0]);
	for (int i = 1; i < 16; i++)
		if (i != 4)
			write_word(" ", files[i]);
	write_text("\n");
	for (word i = files[2]; i < files[3]; i++) {
		word *item = file + 8 * i;
		word result;

		write_file("file: ", item);
		result = ((decrypt_function)setup[0x64 / 4])((void *)item[1], item[2], &item[2]);
		if (result)
			write_word("decrypt: error ", result);
		else
			write_file("program: ", item);
		write_text(result ? "\n" : "");
	}
	if (((const volatile byte *)space)[0])
		write_text(end);
	for (;;) {
	}
}
