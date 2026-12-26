#include "kirk.h"

#include "bytes.h"
#include "hw.h"
#include "registers.h"

enum { KIRK_CLOCK = 1 << 7, KIRK_RESET = 1 << 10, PHYSICAL = 0x1FFFFFFF };
enum { DECRYPT_BLOCK = 1, DECRYPT_WITH_KEY = 7, HASH = 11, DECRYPTION_MODE = 5 };
enum { PHASE_1 = 1, PHASE_2 = 2, PHASE_1_ENDED = 0x01, PHASE_2_ENDED = 0x02, NEEDS_PHASE_2 = 0x10 };

void kirk_start(void)
{
	hw_set(BUS_CLOCK_ENABLE, KIRK_CLOCK);
	hw_write(DEVICE_RESET, hw_read(DEVICE_RESET) & ~KIRK_RESET);
}

static uint32_t physical(const void *at)
{
	return (uint32_t)(uintptr_t)at & PHYSICAL;
}

static uint32_t run_phase(uint32_t phase, uint32_t ends)
{
	uint32_t status;

	hw_write(KIRK_START, phase);
	do {
		status = hw_read(KIRK_STATUS) & ends;
	} while (!status);
	hw_write(KIRK_COMMAND_END, status);
	return status;
}

/* See docs/hardware/kirk.md#command-sequence */
static bool run(uint32_t command, void *to, const void *from)
{
	hw_write(KIRK_COMMAND, command);
	hw_write(KIRK_SOURCE, physical(from));
	hw_write(KIRK_DESTINATION, physical(to));
	hw_sync();
	if (run_phase(PHASE_1, PHASE_1_ENDED | NEEDS_PHASE_2) & NEEDS_PHASE_2) {
		run_phase(PHASE_2, PHASE_2_ENDED);
		return false;
	}
	return hw_read(KIRK_RESULT) == 0;
}

bool kirk_decrypt_block(void *to, const void *from)
{
	return run(DECRYPT_BLOCK, to, from);
}

bool kirk_decrypt_with_key(void *to, uint8_t *data, uint32_t size, uint32_t key)
{
	const uint32_t header[] = {DECRYPTION_MODE, 0, 0, key, size};

	bytes_copy(data, header, KIRK_KEY_HEADER);
	return run(DECRYPT_WITH_KEY, to, data);
}

bool kirk_hash(void *to, uint8_t *data, uint32_t size)
{
	bytes_copy(data, &size, KIRK_HASH_HEADER);
	return run(HASH, to, data);
}
