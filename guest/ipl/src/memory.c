#include "memory.h"

#include "hw.h"
#include "registers.h"

enum { CONTROLLER_CLOCK = 1 << 12, START_COMMAND = 0x8000, COMMAND_IS_BUSY = 1 << 16 };
enum { WRITE_MODE = 0x20, REFRESH = 0x22, CLOSE_ROWS = 0x25 };
/* The first settings keep these bits of the old value. */
enum { KEPT_SETTINGS = 0x31, FIRST_CHANGE = 0x10, SETTINGS = 0x11110400 };

static void wait_for_command(void)
{
	while (hw_read(MEMORY_COMMAND) & COMMAND_IS_BUSY) {
	}
}

/* The commands of the memory chip. See docs/hardware/memory-controller.md#commands */
static void send(uint32_t command, uint32_t parameter)
{
	wait_for_command();
	hw_write(MEMORY_PARAMETER, parameter);
	hw_write(MEMORY_COMMAND, START_COMMAND | command);
	wait_for_command();
}

static void set_controller(void)
{
	hw_write(MEMORY_SETTINGS, (hw_read(MEMORY_SETTINGS) & ~KEPT_SETTINGS) | FIRST_CHANGE);
	hw_write(MEMORY_SETTINGS_38, 0);
	hw_write(MEMORY_SETTINGS, (hw_read(MEMORY_SETTINGS) & KEPT_SETTINGS) | SETTINGS);
	hw_write(MEMORY_SETTINGS_44, 0);
	hw_write(MEMORY_SETTINGS_34, 7);
}

static void calibrate(void)
{
	hw_write(MEMORY_CALIBRATION, 0x1A);
	hw_read(MEMORY_CALIBRATION);
	hw_write(MEMORY_CALIBRATION, 0x18);
	hw_read(MEMORY_CALIBRATION);
	hw_write(MEMORY_CALIBRATION, 0x20);
}

void memory_start(void)
{
	hw_set(BUS_CLOCK_ENABLE, CONTROLLER_CLOCK);
	set_controller();
	calibrate();
	hw_write(MEMORY_REFRESH, 0x80000004);
	send(CLOSE_ROWS, 0x400);
	send(REFRESH, 0);
	send(REFRESH, 0);
	send(WRITE_MODE, 0x31);
	send(WRITE_MODE, 0x20020);
}
