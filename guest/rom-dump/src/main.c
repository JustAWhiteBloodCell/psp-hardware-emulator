/* Copies the boot ROM to the Memory Stick. See docs/rom-dump.md */
#include "../../ipl/src/syscon.h"
#include "../../ipl/src/text.h"
#include "dump.h"
#include "leds.h"

static const char *const RESULTS[] = {
	[DUMP_COMPLETE] = "complete",
	[DUMP_ROM_CHANGES] = "ERROR 1, the two reads are different",
	[DUMP_NO_STICK] = "ERROR 2, no Memory Stick answers",
	[DUMP_NO_FILE] = "ERROR 3, the file for the dump is absent or incorrect",
	[DUMP_NO_SECTOR] = "ERROR 4, the stick refused a sector",
	[DUMP_WRONG_DATA] = "ERROR 5, the stick has different data",
	[DUMP_NO_ROM] = "ERROR 6, the boot ROM is not visible",
};

/* The loader possibly did this work before. An absent answer is thus not an error. */
static void start_power(void)
{
	static const uint8_t is_on = 1;
	uint8_t nothing;

	syscon_start();
	syscon_ask(SYSCON_STICK_POWER, &is_on, sizeof is_on, &nothing, 0);
}

void dump_main(void)
{
	enum dump_result result;

	dump_read();
	start_power();
	leds_start();
	leds_set(LED_STICK);
	result = dump_open();
	if (!result) {
		/* If the console stops in this test, only this LED stays on. */
		leds_set(LED_WLAN);
		result = dump_examine();
		leds_set(LED_STICK);
		result = dump_finish(result);
	}
	/* The LEDs come before the text, because the dump does not need the port. */
	leds_set(result == DUMP_COMPLETE ? LED_BOTH : LED_WLAN);
	text_start();
	text_write("ROM dump: ");
	text_write(RESULTS[result]);
	text_write("\n");
	leds_repeat(result);
}
