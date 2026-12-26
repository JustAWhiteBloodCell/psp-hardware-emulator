/* Starts syscon.c on the host with an invented syscon. The first argument is the fault.
 * It writes the data of the answer, or "no answer". */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/hw.h"
#include "../src/registers.h"
#include "../src/syscon.h"

enum { PIN_TO_SYSCON = 1 << 3, PIN_FROM_SYSCON = 1 << 4 };

static const char *fault;
static uint32_t sent[8], answer[8];
static int sent_count, answer_count, answer_at, exchanges;
static uint32_t pins;

static void add_answer(uint8_t result)
{
	uint8_t bytes[] = {0x01, 7, result, 0x11, 0x22, 0x33, 0x44, 0}, sum = 0;

	for (int i = 0; i < 7; i++)
		sum += bytes[i];
	bytes[7] = ~sum;
	if (!strcmp(fault, "checksum"))
		bytes[7] ^= 1;
	for (answer_count = 0; answer_count < 4; answer_count++)
		answer[answer_count] = bytes[answer_count * 2] << 8 | bytes[answer_count * 2 + 1];
	answer_at = 0;
}

/* The command is 01 02 and the checksum FC, or 24 03 32 and A6 with an argument. */
static int is_correct_command(void)
{
	if (!strcmp(fault, "argument"))
		return sent_count == 2 && sent[0] == 0x2403 && sent[1] == 0x32A6;
	return sent_count == 2 && sent[0] == 0x0102 && sent[1] == 0xFC00;
}

static void do_command(void)
{
	exchanges++;
	if (!strcmp(fault, "silent") || !is_correct_command())
		return;
	if (!strcmp(fault, "again") && exchanges < 3)
		add_answer(0x80);
	else
		add_answer(!strcmp(fault, "refused") ? 0x84 : 0x82);
	pins |= PIN_FROM_SYSCON;
}

uint32_t hw_read(uint32_t address)
{
	switch (address) {
	case SYSCON_STATUS:
		return answer_at < answer_count ? 4 : 0;
	case SYSCON_DATA:
		return answer[answer_at++];
	case SYSCON_RAW_INTERRUPTS:
		return !strcmp(fault, "overrun");
	case GPIO_INTERRUPT_STATUS:
		return pins;
	}
	return 0;
}

void hw_write(uint32_t address, uint32_t value)
{
	if (address == SYSCON_DATA)
		sent[sent_count++ % 8] = value;
	else if (address == GPIO_INTERRUPT_CLEAR)
		pins &= ~value;
	else if (address == GPIO_CLEAR)
		sent_count = 0;
	else if (address == GPIO_SET && value == PIN_TO_SYSCON)
		do_command();
}

int main(int count, char **arguments)
{
	const uint8_t selection = SYSCON_HIDDEN_ADDRESS;
	uint8_t data[4];
	bool is_correct;

	fault = count > 1 ? arguments[1] : "";
	syscon_start();
	is_correct = strcmp(fault, "argument")
	             ? syscon_read(SYSCON_VERSION, data, sizeof data)
	             : syscon_ask(SYSCON_READ_SCRATCHPAD, &selection, 1, data, sizeof data);
	if (!is_correct)
		return puts("no answer") < 0;
	printf("%02x %02x %02x %02x, exchanges %d, status %02x\n", data[0], data[1], data[2], data[3],
	       exchanges, syscon_status());
	return EXIT_SUCCESS;
}
