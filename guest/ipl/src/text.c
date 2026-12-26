#include "text.h"

#include "hw.h"
#include "registers.h"

enum { PORT_BUS_CLOCK = 1 << 14, PORT_CLOCK = 1 << 9, PORT_IO = 1 << 19 };
enum { SEND_QUEUE_IS_FULL = 1 << 5 };

/* The values of the 1.50 IPL, for 9600 bits each second. */
void text_start(void)
{
	hw_set(BUS_CLOCK_ENABLE, PORT_BUS_CLOCK);
	hw_set(DEVICE_CLOCK_ENABLE, PORT_CLOCK);
	hw_set(IO_ENABLE, PORT_IO);
	hw_write(UART_DIVISOR, 0x9C);
	hw_write(UART_DIVISOR_FRACTION, 0x30);
	hw_write(UART_LINE_CONTROL, 0x70);
	hw_write(UART_CONTROL, 0x301);
}

static void write_character(char character)
{
	while (hw_read(UART_STATUS) & SEND_QUEUE_IS_FULL) {
	}
	hw_write(UART_DATA, (uint8_t)character);
}

void text_write(const char *text)
{
	while (*text)
		write_character(*text++);
}

void text_write_hex(uint32_t value)
{
	for (int shift = 28; shift >= 0; shift -= 4)
		write_character("0123456789abcdef"[value >> shift & 15]);
}
