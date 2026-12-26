/* Starts power.c on the host with invented answers of syscon. The first argument is the case.
 * It writes the lines of the IPL, and then "start", "wake up" or "stop". */
#include <stdio.h>
#include <string.h>

#include "../src/hw.h"
#include "../src/power.h"
#include "../src/syscon.h"
#include "../src/text.h"

static const char *answers;

void syscon_start(void)
{
}

bool syscon_read(enum syscon_command command, uint8_t *data, uint32_t size)
{
	memset(data, 0, size);
	if (command == SYSCON_VERSION)
		return strcmp(answers, "no version") != 0;
	/* The other bits of the reason must have no effect. */
	data[0] = strcmp(answers, "resume") ? 0x7F : 0x80;
	return command == SYSCON_START_REASON && strcmp(answers, "no reason") != 0;
}

uint32_t hw_read(uint32_t address)
{
	(void)address;
	return 0;
}

void text_write(const char *text)
{
	fputs(text, stdout);
}

void text_write_hex(uint32_t value)
{
	printf("%08x", value);
}

int main(int count, char **arguments)
{
	answers = count > 1 ? arguments[1] : "";
	static const char *const names[] = {"stop", "start", "wake up"};

	puts(names[power_start()]);
	return 0;
}
