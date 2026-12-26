#include "kernel.h"

MODULE("invented_sysmem");

static word zero[300];
static word number = 0x5A5A1234;
static word *const pointer = &number;

static int is_zero(void)
{
	for (int i = 0; i < 300; i++)
		if (((volatile word *)zero)[i])
			return 0;
	return 1;
}

int module_start(word size, const word *setup)
{
	word *loadcore = (word *)setup[0x54 / 4];

	write_word("sysmem: size ", size);
	write_word(", data ", *(word *volatile *)&pointer == &number ? number : 0);
	write_text(is_zero() ? ", zero ok\n" : ", zero ERROR\n");
	for (int i = 1; i <= 0x50 / 4; i++)
		if (i != 0x4C / 4)
			write_word(i == 1 ? "memory:" " " : " ", setup[i]);
	write_text("\n");
	((void (*)(int))setup[0x4C / 4])('P');
	write_text("\n");
	loadcore[0x28 / 4] = 0x88012300;
	loadcore[0x48 / 4] = 0x88300000;
	return 0;
}
