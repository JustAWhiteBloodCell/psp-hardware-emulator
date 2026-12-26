#include "syscon.h"

#include <stddef.h>

#include "bytes.h"
#include "hw.h"
#include "registers.h"

enum { SYSTEM_CLOCK = 1 << 0, PORT_CLOCK = 1 << 0, GPIO_CLOCK = 1 << 23, PORT_IO = 1 << 24 };
enum { TO_SYSCON = 1 << 3, FROM_SYSCON = 1 << 4 };
enum { WORDS_OF_16_BITS = 0xCF, PORT_OFF = 4, PORT_ON = 6, HAS_DATA = 1 << 2, OVERRUN = 1 << 0 };
enum { MOST_WORDS = 8, MOST_READS = 2000000, MOST_TRIES = 16 };
/* The parts of an answer. */
enum { STATUS = 0, LENGTH = 1, RESULT = 2, DATA = 3, SUCCESS = 0x82, AGAIN = 0x80, AGAIN_TOO = 0x81 };
/* The bytes of a command before its data. */
enum { HEADER = 2 };

static uint8_t last_status;

/* See docs/hardware/ipl-1.50.md#4-syscon-port */
void syscon_start(void)
{
	hw_set(SPI_CLOCK_SELECT, SYSTEM_CLOCK);
	hw_set(DEVICE_CLOCK_ENABLE, PORT_CLOCK | GPIO_CLOCK);
	hw_set(IO_ENABLE, PORT_IO);
	hw_write(SYSCON_CONTROL_0, WORDS_OF_16_BITS);
	hw_write(SYSCON_CONTROL_1, PORT_OFF);
	hw_write(SYSCON_INTERRUPT_ENABLE, 0);
	hw_write(SYSCON_DMA_CONTROL, 0);
	hw_write(GPIO_CLEAR, TO_SYSCON);
	hw_set(GPIO_OUTPUT_ENABLE, TO_SYSCON);
	hw_set(GPIO_INPUT_ENABLE, FROM_SYSCON);
	hw_set(GPIO_IO_ENABLE, TO_SYSCON | FROM_SYSCON);
	hw_write(GPIO_LEVEL, hw_read(GPIO_LEVEL) & ~(uint32_t)FROM_SYSCON);
	hw_write(GPIO_FALLING, hw_read(GPIO_FALLING) & ~(uint32_t)FROM_SYSCON);
	hw_set(GPIO_RISING, FROM_SYSCON);
	hw_write(GPIO_INTERRUPT_CLEAR, FROM_SYSCON);
	hw_write(GPIO_INTERRUPT_ENABLE, FROM_SYSCON);
}

static uint8_t checksum(const uint8_t *data, uint32_t size)
{
	uint8_t sum = 0;

	while (size--)
		sum += *data++;
	return ~sum;
}

/* See docs/hardware/ipl-1.50.md#5-syscon-commands */
static void send(uint8_t command, const uint8_t *argument, uint32_t size)
{
	uint8_t bytes[MOST_WORDS * 2] = {command, HEADER + size};

	bytes_copy(bytes + HEADER, argument, size);
	bytes[HEADER + size] = checksum(bytes, HEADER + size);
	hw_write(GPIO_CLEAR, TO_SYSCON);
	for (int i = 0; i < MOST_WORDS && hw_read(SYSCON_STATUS) & HAS_DATA; i++)
		hw_read(SYSCON_DATA);
	hw_write(SYSCON_INTERRUPT_CLEAR, 3);
	for (uint32_t at = 0; at <= HEADER + size; at += 2)
		hw_write(SYSCON_DATA, bytes[at] << 8 | bytes[at + 1]);
	hw_write(SYSCON_CONTROL_1, PORT_ON);
	hw_write(GPIO_SET, TO_SYSCON);
}

/* The official IPL has no limit for this wait. */
static bool wait_for_answer(void)
{
	for (int i = 0; i < MOST_READS; i++) {
		if (hw_read(GPIO_INTERRUPT_STATUS) & FROM_SYSCON) {
			hw_write(GPIO_INTERRUPT_CLEAR, FROM_SYSCON);
			return true;
		}
	}
	return false;
}

static bool receive(uint8_t *answer)
{
	bool is_correct = !(hw_read(SYSCON_RAW_INTERRUPTS) & OVERRUN);

	for (int i = 0; i < MOST_WORDS; i++) {
		uint32_t word = hw_read(SYSCON_STATUS) & HAS_DATA ? hw_read(SYSCON_DATA) : 0;

		answer[i * 2] = word >> 8;
		answer[i * 2 + 1] = word;
	}
	return is_correct && answer[LENGTH] >= DATA && answer[LENGTH] < MOST_WORDS * 2
	       && answer[answer[LENGTH]] == checksum(answer, answer[LENGTH]);
}

static bool exchange(uint8_t command, const uint8_t *argument, uint32_t size, uint8_t *answer)
{
	bool is_correct;

	send(command, argument, size);
	is_correct = wait_for_answer() && receive(answer);
	hw_write(SYSCON_CONTROL_1, PORT_OFF);
	hw_write(GPIO_CLEAR, TO_SYSCON);
	return is_correct;
}

bool syscon_ask(enum syscon_command command, const uint8_t *argument, uint32_t argument_size,
                uint8_t *data, uint32_t size)
{
	uint8_t answer[MOST_WORDS * 2];

	for (int i = 0; i < MOST_TRIES; i++) {
		if (!exchange(command, argument, argument_size, answer))
			return false;
		if (answer[RESULT] == AGAIN || answer[RESULT] == AGAIN_TOO)
			continue;
		if (answer[RESULT] != SUCCESS || answer[LENGTH] < DATA + size)
			return false;
		bytes_copy(data, answer + DATA, size);
		last_status = answer[STATUS];
		return true;
	}
	return false;
}

bool syscon_read(enum syscon_command command, uint8_t *data, uint32_t size)
{
	return syscon_ask(command, NULL, 0, data, size);
}

uint8_t syscon_status(void)
{
	return last_status;
}
