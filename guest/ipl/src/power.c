#include "power.h"

#include "bytes.h"
#include "hw.h"
#include "registers.h"
#include "syscon.h"
#include "text.h"

/* From this version, the official IPL selects a core voltage. We do not know the values. */
enum { FIRST_VERSION_WITH_VOLTAGE = 0x14, IS_RESUME = 1 << 7 };

static bool is_cold_start(void)
{
	uint8_t reason[2];

	if (!syscon_read(SYSCON_START_REASON, reason, sizeof reason)) {
		text_write("start reason: ERROR, no answer from syscon\n");
		return false;
	}
	if (reason[0] & IS_RESUME)
		text_write("start reason: ERROR, a return from sleep is not possible\n");
	return !(reason[0] & IS_RESUME);
}

bool power_start(void)
{
	uint8_t version[4];

	syscon_start();
	if (!syscon_read(SYSCON_VERSION, version, sizeof version)) {
		text_write("syscon: ERROR, no answer\n");
		return false;
	}
	text_write("syscon: version ");
	text_write_hex(bytes_32(version));
	text_write("\n");
	if (hw_read(CHIP_VERSION) >> 24 >= FIRST_VERSION_WITH_VOLTAGE)
		text_write("core voltage: NOT SET, see docs/own-ipl.md#power\n");
	return is_cold_start();
}
