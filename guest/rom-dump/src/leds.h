/* The two LEDs of the Memory Stick and the WLAN. See docs/rom-dump.md#leds */
#ifndef LEDS_H
#define LEDS_H

#include <stdint.h>

/* The pins of GPIO. See docs/hardware/gpio.md#pins */
enum leds { LED_NONE = 0, LED_STICK = 1 << 6, LED_WLAN = 1 << 7, LED_BOTH = LED_STICK | LED_WLAN };

/* The two LEDs are off after the start. */
void leds_start(void);
void leds_set(enum leds leds);
/* Flashes this number of times, then waits, and never ends. With 0, the LEDs stay on. */
void leds_repeat(uint32_t flashes) __attribute__((noreturn));

#endif
