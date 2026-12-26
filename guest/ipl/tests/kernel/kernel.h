/* Our own small modules in the place of sysmem and loadcore. They write what they receive.
 * See docs/own-ipl.md#tests */
#ifndef KERNEL_H
#define KERNEL_H

typedef unsigned int word;
typedef unsigned char byte;

struct information {
	unsigned short attributes;
	byte version[2];
	char name[28];
	void *global_pointer;
	const void *exports, *exports_end, *imports, *imports_end;
};

/* These two values are in the module, and thus the test sees if the relocation is correct. */
#define MODULE(title) \
	static const word table[25] = {0x12345678}; \
	__attribute__((section(".rodata.sceModuleInfo"), used)) \
	static const struct information information = \
		{0x1007, {1, 1}, title, 0, table, table, table, table + 25}

static void write_text(const char *text)
{
	while (*text)
		*(volatile word *)0xBE4C0000 = (byte)*text++;
}

static void write_word(const char *name, word value)
{
	write_text(name);
	for (int shift = 28; shift >= 0; shift -= 4) {
		const char digit[2] = {"0123456789abcdef"[value >> shift & 15], 0};

		write_text(digit);
	}
}

static inline word sum_of(const byte *data, word size)
{
	word sum = 0;

	while (size--)
		sum = sum * 31 + *data++;
	return sum;
}

#endif
