#include "stick.h"

#include "../../ipl/src/hw.h"
#include "../../ipl/src/registers.h"
#include "port.h"

#define STICK_CLOCK_ENABLE 0x1C100054
#define STICK_PACKET 0x1D200030
#define STICK_FIFO 0x1D200034
#define STICK_STATUS 0x1D200038
#define STICK_CONTROL 0x1D20003C

enum { STICK_CLOCK = 1 << 8, STICK_BUS = 1 << 10, STICK_IO = 1 << 4, STICK_RESET = 1 << 8 };
enum { CONTROL_RESET = 1 << 15 };
/* The status of the controller. */
enum { NO_ANSWER = 1 << 8, WRONG_CRC = 1 << 9, READY = 1 << 12, HAS_INT = 1 << 13, HAS_FIFO = 1 << 14 };
enum packet { READ_LONG_DATA = 2, GET_INT = 7, EX_SET_CMD = 9, WRITE_LONG_DATA = 13 };
enum command { READ_DATA = 0x20, WRITE_DATA = 0x21 };
/* The INT register of the stick. */
enum { REFUSED = 1 << 0, NEEDS_DATA = 1 << 5, ERROR = 1 << 6, COMPLETE = 1 << 7 };
enum { COMMAND_SIZE = 7, SECTOR_SIZE = SECTOR_WORDS * 4 };
/* In cycles. At 333 MHz, these are 3 s and 0.2 s. */
enum { MOST_TICKS = 1 << 30, MOST_START_TICKS = 1 << 26 };

static bool wait_for(uint32_t bit)
{
	uint32_t start = port_ticks();

	while (port_ticks() - start < MOST_TICKS) {
		uint32_t status = port_read_16(STICK_STATUS);

		if (status & NO_ANSWER)
			return false;
		if (status & bit)
			return true;
	}
	return false;
}

static bool start_packet(enum packet packet, uint32_t size)
{
	port_write_16(STICK_PACKET, packet << 12 | size);
	return wait_for(HAS_FIFO);
}

static bool end_packet(void)
{
	return wait_for(READY) && !(port_read_16(STICK_STATUS) & WRONG_CRC);
}

/* The FIFO always moves two words. */
static bool receive(enum packet packet, uint32_t size, uint32_t *words)
{
	if (!start_packet(packet, size))
		return false;
	for (uint32_t at = 0; at * 4 < size; at += 2) {
		if (!wait_for(HAS_FIFO))
			return false;
		words[at] = hw_read(STICK_FIFO);
		words[at + 1] = hw_read(STICK_FIFO);
	}
	return end_packet();
}

static bool send(enum packet packet, uint32_t size, const uint32_t *words)
{
	if (!start_packet(packet, size))
		return false;
	for (uint32_t at = 0; at * 4 < size; at += 2) {
		if (!wait_for(HAS_FIFO))
			return false;
		hw_write(STICK_FIFO, words[at]);
		hw_write(STICK_FIFO, words[at + 1]);
	}
	return end_packet();
}

static bool read_interrupt(uint32_t *interrupt)
{
	uint32_t words[2];

	if (!receive(GET_INT, 1, words))
		return false;
	*interrupt = words[0] & 0xFF;
	return true;
}

/* Waits for the end of an operation, and examines if it is the expected one. */
static bool wait_for_interrupt(uint32_t expected)
{
	uint32_t interrupt, start = port_ticks();

	if (!wait_for(HAS_INT))
		return false;
	do {
		if (!read_interrupt(&interrupt) || interrupt & (ERROR | REFUSED))
			return false;
		if (interrupt & expected)
			return true;
	} while (port_ticks() - start < MOST_TICKS);
	return false;
}

/* See docs/hardware/memory-stick-media.md#packets. The high byte of a number is first. */
static bool start_command(enum command command, uint32_t sector)
{
	const uint32_t one_sector = 1 << 16;
	const uint32_t words[2] = {
		command | one_sector | sector >> 24 << 24,
		(sector >> 16 & 0xFF) | (sector & 0xFF00) | (sector & 0xFF) << 16,
	};

	return send(EX_SET_CMD, COMMAND_SIZE, words) && wait_for_interrupt(NEEDS_DATA);
}

static void reset_controller(void)
{
	uint32_t start = port_ticks();

	hw_set(STICK_CLOCK_ENABLE, STICK_CLOCK);
	hw_set(BUS_CLOCK_ENABLE, STICK_BUS);
	hw_set(IO_ENABLE, STICK_IO);
	hw_write(DEVICE_RESET, hw_read(DEVICE_RESET) & ~(uint32_t)STICK_RESET);
	port_write_16(STICK_CONTROL, CONTROL_RESET);
	while (port_read_16(STICK_CONTROL) & CONTROL_RESET && port_ticks() - start < MOST_TICKS) {
	}
}

bool stick_start(void)
{
	uint32_t interrupt, start;

	reset_controller();
	start = port_ticks();
	do {
		if (read_interrupt(&interrupt) && interrupt & COMPLETE)
			return !(interrupt & ERROR);
	} while (port_ticks() - start < MOST_START_TICKS);
	return false;
}

bool stick_read(uint32_t sector, uint32_t *words)
{
	return start_command(READ_DATA, sector) && receive(READ_LONG_DATA, SECTOR_SIZE, words)
	       && wait_for_interrupt(COMPLETE);
}

bool stick_write(uint32_t sector, const uint32_t *words)
{
	return start_command(WRITE_DATA, sector) && send(WRITE_LONG_DATA, SECTOR_SIZE, words)
	       && wait_for_interrupt(COMPLETE);
}
