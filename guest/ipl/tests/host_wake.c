/* Starts wake.c on the host. All arguments are hexadecimal.
 * "address HIDDEN SEED_LOW SEED_HIGH FUSE_LOW FUSE_HIGH" writes the address.
 * "values STATUS BUTTONS SUPPLY BATTERY_STATUS CAPACITY FULL_CAPACITY FUNCTION REASON REQUEST CLOCK"
 * writes the words. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/wake.h"

static void show_address(const uint32_t *numbers)
{
	uint8_t seed[WAKE_SEED_SIZE];

	for (int i = 0; i < WAKE_SEED_SIZE; i++)
		seed[i] = numbers[1 + i / 4] >> i % 4 * 8;
	printf("%08x\n", wake_address(numbers[0], seed, &numbers[3]));
}

static void show_values(const uint32_t *numbers)
{
	const struct wake_answers answers = {
		.status = numbers[0], .buttons = numbers[1], .supply = numbers[2],
		.battery_status = numbers[3], .capacity = numbers[4], .full_capacity = numbers[5],
		.reason = numbers[7], .request = numbers[8], .clock = numbers[9],
	};
	uint32_t values[WAKE_VALUES_SIZE / 4];

	/* The graphics memory has old data after a sleep. */
	memset(values, 0xA5, sizeof values);
	wake_fill(values, &answers, numbers[6]);
	for (int i = 0; i < WAKE_VALUES_SIZE / 4; i++)
		printf("%08x\n", values[i]);
}

int main(int count, char **arguments)
{
	uint32_t numbers[10] = {0};

	for (int i = 2; i < count && i < 12; i++)
		numbers[i - 2] = strtoul(arguments[i], NULL, 16);
	if (count == 7 && !strcmp(arguments[1], "address"))
		show_address(numbers);
	else if (count == 12 && !strcmp(arguments[1], "values"))
		show_values(numbers);
	else
		return EXIT_FAILURE;
	return EXIT_SUCCESS;
}
