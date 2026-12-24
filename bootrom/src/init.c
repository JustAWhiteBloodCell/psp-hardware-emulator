// See docs/hardware/boot-rom.md#2-hardware-initialization
#include "init.h"

#include "hw.h"
#include "registers.h"

#define DEVICE_CLOCK_GPIO (1u << 23)
#define BUS_CLOCK_GRAPHICS (7u << 1)
#define BUS_CLOCK_KIRK (1u << 7)
#define BUS_CLOCK_NAND (1u << 13)
#define BUS_CLOCK_PERIPHERAL (1u << 14)
#define RESET_GRAPHICS (1u << 3)
#define RESET_KIRK (1u << 10)
#define IO_NAND (1u << 1)
#define IO_AUDIO_CLOCK (1u << 11)
#define GPIO_BOOT_SOURCE (1u << 4)
#define GRAPHICS_RESET_BUSY 1u

#define GPIO_SETUP_LOOPS 100
#define BOOT_SOURCE_LOOPS 1000

static void set_bits(uint32_t address, uint32_t bits) {
    hw_write(address, hw_read(address) | bits);
}

static void clear_bits(uint32_t address, uint32_t bits) {
    hw_write(address, hw_read(address) & ~bits);
}

static void start_graphics_memory(void) {
    hw_write(GRAPHICS_MEMORY_RESET, 1);
    while (hw_read(GRAPHICS_MEMORY_RESET) & GRAPHICS_RESET_BUSY) {}
    hw_write(GRAPHICS_MEMORY_ENABLE, 1);
}

void init_hardware(void) {
    set_bits(DEVICE_CLOCK_ENABLE, DEVICE_CLOCK_GPIO);
    set_bits(BUS_CLOCK_ENABLE,
             BUS_CLOCK_GRAPHICS | BUS_CLOCK_KIRK | BUS_CLOCK_NAND | BUS_CLOCK_PERIPHERAL);
    clear_bits(DEVICE_RESET, RESET_GRAPHICS | RESET_KIRK);
    set_bits(IO_ENABLE, IO_NAND);
    clear_bits(GPIO_OUTPUT_ENABLE, GPIO_BOOT_SOURCE);
    set_bits(GPIO_INPUT_ENABLE, GPIO_BOOT_SOURCE);
    hw_delay(GPIO_SETUP_LOOPS);
    start_graphics_memory();
}

bool init_selects_memory_stick(void) {
    if (hw_read(CLOCK_FREQUENCY) >> 16) {
        set_bits(IO_ENABLE, IO_AUDIO_CLOCK);
    } else {
        set_bits(GPIO_PIN_ENABLE, GPIO_BOOT_SOURCE);
    }
    hw_delay(BOOT_SOURCE_LOOPS);
    return hw_read(GPIO_INPUT) & GPIO_BOOT_SOURCE;
}
