#include "leds.h"

#include "../../ipl/src/hw.h"
#include "../../ipl/src/registers.h"
#include "../../ipl/src/syscon.h"
#include "port.h"

enum { GPIO_CLOCK = 1 << 23 };
/* The data of the syscon command. See docs/hardware/syscon.md#switches */
enum { STICK_ON = 0x50, WLAN_ON = 0x90 };
/* We do not know the clock of the CPU at this time. A flash has 0.2 s at 222 MHz. */
enum { FLASH = 45000000, PAUSE = 6 };

static void permit(uint8_t led)
{
	uint8_t nothing;

	syscon_ask(SYSCON_LEDS, &led, sizeof led, &nothing, 0);
}

void leds_start(void)
{
	permit(STICK_ON);
	permit(WLAN_ON);
	hw_set(DEVICE_CLOCK_ENABLE, GPIO_CLOCK);
	leds_set(LED_NONE);
	hw_set(GPIO_OUTPUT_ENABLE, LED_BOTH);
	hw_set(GPIO_IO_ENABLE, LED_BOTH);
}

void leds_set(enum leds leds)
{
	hw_write(GPIO_CLEAR, LED_BOTH & ~leds);
	hw_write(GPIO_SET, leds);
}

static void wait(uint32_t flashes)
{
	for (; flashes; flashes--) {
		uint32_t start = port_ticks();

		while (port_ticks() - start < FLASH) {
		}
	}
}

void leds_repeat(uint32_t flashes)
{
	for (;;) {
		for (uint32_t i = 0; i < flashes; i++) {
			leds_set(LED_BOTH);
			wait(1);
			leds_set(LED_NONE);
			wait(1);
		}
		wait(PAUSE);
	}
}
