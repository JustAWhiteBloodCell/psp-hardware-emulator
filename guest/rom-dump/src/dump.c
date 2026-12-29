#include "dump.h"

#include "../../ipl/src/bytes.h"
#include "../../ipl/src/hw.h"
#include "area.h"
#include "stick.h"

#define BOOT_ROM 0x1FC00000
#define SHARED_RAM 0x1FD00000
enum { ROM_SIZE = 0x1000, ROM_WORDS = ROM_SIZE / 4, PARTS = ROM_WORDS / PART_WORDS };

static uint32_t copies[2][ROM_WORDS];

void dump_read(void)
{
	for (int copy = 0; copy < 2; copy++)
		for (int i = 0; i < ROM_WORDS; i++)
			copies[copy][i] = hw_read(BOOT_ROM + i * 4);
}

/* The boot ROM is visible only while the shared RAM is at its first address. This changes two words
 * of the RAM for a short time. See docs/rom-dump.md#is-the-boot-rom-visible */
static bool has_shared_ram(void)
{
	uint32_t first = hw_read(SHARED_RAM), second = hw_read(SHARED_RAM + 4);
	bool is_ram;

	hw_write(SHARED_RAM, ~first);
	hw_write(SHARED_RAM + 4, first);
	hw_sync();
	is_ram = hw_read(SHARED_RAM) == ~first && hw_read(SHARED_RAM + 4) == first
	         && hw_read(BOOT_ROM) == copies[0][0];
	hw_write(SHARED_RAM, first);
	hw_write(SHARED_RAM + 4, second);
	hw_sync();
	return is_ram;
}

enum dump_result dump_open(void)
{
	int error;

	if (!stick_start())
		return DUMP_NO_STICK;
	error = area_open();
	return error ? error : area_start(DUMP_NO_ROM);
}

enum dump_result dump_examine(void)
{
	if (!bytes_are_equal(copies[0], copies[1], ROM_SIZE))
		return DUMP_ROM_CHANGES;
	for (int i = 1; i < ROM_WORDS; i++)
		if (copies[0][i] != copies[0][0])
			return has_shared_ram() ? DUMP_COMPLETE : DUMP_NO_ROM;
	return DUMP_NO_ROM;
}

enum dump_result dump_finish(enum dump_result examined)
{
	int error = examined;

	if (!error)
		error = area_report(AREA_INCOMPLETE, 0);
	for (int i = 0; !error && i < AREA_PARTS; i++)
		error = area_write_part(i, copies[i / PARTS] + i % PARTS * PART_WORDS);
	if (!error)
		return area_report(AREA_COMPLETE, 0);
	/* If this write also fails, the report is not complete, and the LEDs show the first error. */
	area_report(AREA_INCOMPLETE, error);
	return error;
}
