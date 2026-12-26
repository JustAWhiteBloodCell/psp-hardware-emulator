#include "resume.h"

#include "address.h"
#include "bytes.h"
#include "cache.h"
#include "hw.h"
#include "kernel.h"
#include "pll.h"
#include "program.h"
#include "registers.h"
#include "syscon.h"
#include "text.h"
#include "wake.h"

/* The kernel restores the scratchpad, so the stack can stay there. */
#define STACK 0x80013E00
enum { HAS_BATTERY = 1 << 1, JAL = 3 };

static bool read_battery(struct wake_answers *answers)
{
	uint8_t capacity[3], full[2];

	if (!(answers->supply & HAS_BATTERY))
		return true;
	if (!syscon_read(SYSCON_CAPACITY, capacity, sizeof capacity)
	    || !syscon_read(SYSCON_FULL_CAPACITY, full, sizeof full))
		return false;
	answers->battery_status = capacity[0];
	answers->capacity = bytes_16(capacity + 1);
	answers->full_capacity = bytes_16(full);
	return true;
}

static bool read_answers(struct wake_answers *answers)
{
	uint8_t reason[2], clock[4], buttons[4];

	*answers = (struct wake_answers){0};
	if (!syscon_read(SYSCON_START_REASON, reason, sizeof reason)
	    || !syscon_read(SYSCON_START_REQUEST, &answers->request, 1)
	    || !syscon_read(SYSCON_CLOCK, clock, sizeof clock)
	    || !syscon_read(SYSCON_SUPPLY, &answers->supply, 1) || !read_battery(answers)
	    || !syscon_read(SYSCON_BUTTONS, buttons, sizeof buttons))
		return false;
	answers->reason = reason[0];
	answers->clock = bytes_32(clock);
	answers->buttons = bytes_32(buttons);
	answers->status = syscon_status();
	return true;
}

static bool read_scratchpad(uint8_t selection, uint8_t *data, uint32_t size)
{
	return syscon_ask(SYSCON_READ_SCRATCHPAD, &selection, 1, data, size);
}

/* The kernel left a jal and the word 0 at the address. */
static bool is_entry(uint32_t address)
{
	const uint32_t *words = without_cache(address);

	return address && words[0] >> 26 == JAL && !words[1];
}

void resume_kernel(void)
{
	/* The kernel reads this in the graphics memory. */
	static uint32_t values[WAKE_VALUES_SIZE / 4];
	const uint32_t fuse_id[] = {hw_read(FUSE_ID_LOW), hw_read(FUSE_ID_HIGH)};
	uint8_t hidden[4], seed[WAKE_SEED_SIZE];
	struct wake_answers answers;
	uint32_t address;

	if (!read_scratchpad(SYSCON_HIDDEN_ADDRESS, hidden, sizeof hidden)
	    || !read_scratchpad(SYSCON_SEED, seed, sizeof seed) || !read_answers(&answers)) {
		text_write("wake-up: ERROR, no answer from syscon\n");
		return;
	}
	address = wake_address(bytes_32(hidden), seed, fuse_id);
	if (!is_entry(address)) {
		text_write("wake-up: ERROR, the data of the sleep is not correct\n");
		return;
	}
	wake_fill(values, &answers, (uint32_t)(uintptr_t)pll_set);
	kernel_set_hardware();
	text_write("wake-up: the kernel continues\n");
	cache_empty();
	/* The kernel gets the structure as its first argument. */
	program_call(address, (uint32_t)(uintptr_t)values, 0, STACK);
}
