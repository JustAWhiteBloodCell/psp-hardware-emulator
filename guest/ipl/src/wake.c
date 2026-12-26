#include "wake.h"

#include "sha1.h"

/* The words of the structure. See docs/hardware/wake-up-1.50.md#structure */
enum { SIZE = 0x00 / 4, REASON = 0x04 / 4, REQUEST = 0x08 / 4, SET_PLL = 0x14 / 4, STATUS = 0x18 / 4,
       CLOCK = 0x1C / 4, BUTTONS = 0x20 / 4, SUPPLY = 0x24 / 4, BATTERY_STATUS = 0x28 / 4,
       CAPACITY = 0x2C / 4, FULL_CAPACITY = 0x30 / 4 };
/* Bits 3 to 23 are different in each sleep. */
enum { VARIABLE_BITS = 0x00FFFFF8 };
#define FIRST_ADDRESS 0x89000000u

uint32_t wake_address(uint32_t hidden, const uint8_t seed[WAKE_SEED_SIZE], const uint32_t fuse_id[2])
{
	uint32_t words[SHA1_WORDS];
	uint32_t address = hidden;

	sha1_short(words, seed, WAKE_SEED_SIZE);
	words[0] ^= fuse_id[0];
	words[1] ^= fuse_id[1];
	sha1_short(words, words, sizeof words);
	for (int i = 0; i < SHA1_WORDS; i++)
		address ^= words[i];
	return (address & ~(uint32_t)VARIABLE_BITS) == FIRST_ADDRESS ? address : 0;
}

void wake_fill(uint32_t values[WAKE_VALUES_SIZE / 4], const struct wake_answers *answers, uint32_t set_pll)
{
	for (int i = 0; i < WAKE_VALUES_SIZE / 4; i++)
		values[i] = 0;
	values[SIZE] = WAKE_VALUES_SIZE;
	values[REASON] = answers->reason;
	values[REQUEST] = answers->request;
	values[SET_PLL] = set_pll;
	values[STATUS] = answers->status;
	values[CLOCK] = answers->clock;
	values[BUTTONS] = answers->buttons;
	values[SUPPLY] = answers->supply;
	values[BATTERY_STATUS] = answers->battery_status;
	values[CAPACITY] = answers->capacity;
	values[FULL_CAPACITY] = answers->full_capacity;
}
