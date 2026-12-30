// See docs/hardware/boot-rom.md#9-memory-stick
#include "stick.h"

#include <stdbool.h>

#include "bits.h"
#include "errors.h"
#include "hw.h"
#include "registers.h"

#define DEVICE_CLOCK_STICK (1u << 8)
#define BUS_CLOCK_STICK (1u << 10)
#define RESET_STICK (1u << 8)
#define IO_STICK (1u << 4)

#define CONTROL_RESET (1u << 15)

#define STATUS_NO_ANSWER (1u << 8)
#define STATUS_CRC_ERROR (1u << 9)
#define STATUS_COMPLETE (1u << 12)
#define STATUS_INTERRUPT (1u << 13)
#define STATUS_FIFO_READY (1u << 14)
#define STATUS_ERRORS (STATUS_NO_ANSWER | STATUS_CRC_ERROR)

// The code of a packet and its number of bytes.
#define PACKET_READ_SECTOR 0x2200
#define PACKET_READ_REGISTERS 0x4008
#define PACKET_GET_INTERRUPT 0x7001
#define PACKET_SELECT_REGISTERS 0x8004
#define PACKET_SET_COMMAND 0x9007

// 8 registers from 0x00 for reads, and 6 registers from 0x10 for writes.
#define REGISTER_WINDOWS 0x06100800
// READ_DATA for one sector. The address follows.
#define READ_ONE_SECTOR 0x00010020

#define INTERRUPT_REFUSED 0x01u
#define INTERRUPT_SECTOR_READY 0x20u
#define INTERRUPT_ERROR 0x40u
#define INTERRUPT_COMMAND_COMPLETE 0x80u
#define INTERRUPT_LAST (INTERRUPT_REFUSED | INTERRUPT_ERROR | INTERRUPT_COMMAND_COMPLETE)

#define FIRST_SECTOR 16
#define SECTORS_PER_BLOCK 8
#define SECTOR_SIZE 512

static void start_controller(void) {
    set_bits(DEVICE_CLOCK_ENABLE_1, DEVICE_CLOCK_STICK);
    set_bits(BUS_CLOCK_ENABLE, BUS_CLOCK_STICK);
    clear_bits(BUS_CLOCK_ENABLE, BUS_CLOCK_STICK);
    clear_bits(DEVICE_CLOCK_ENABLE_1, DEVICE_CLOCK_STICK);
    clear_bits(DEVICE_RESET, RESET_STICK);
    set_bits(DEVICE_CLOCK_ENABLE_1, DEVICE_CLOCK_STICK);
    set_bits(BUS_CLOCK_ENABLE, BUS_CLOCK_STICK);
    set_bits(IO_ENABLE, IO_STICK);
    hw_write16(STICK_CONTROL, CONTROL_RESET);
    while (hw_read16(STICK_CONTROL) & CONTROL_RESET) {}
}

// Returns false if the packet has an error.
static bool wait_for(uint32_t status_bit) {
    uint32_t status;
    do {
        status = hw_read16(STICK_STATUS);
    } while (!(status & (status_bit | STATUS_ERRORS)));
    return !(status & STATUS_ERRORS);
}

static void start_packet(uint32_t packet) {
    while (!(hw_read16(STICK_STATUS) & STATUS_COMPLETE)) {}
    hw_write16(STICK_PACKET, packet);
}

static bool send(uint32_t packet, uint32_t first, uint32_t second) {
    start_packet(packet);
    if (!wait_for(STATUS_FIFO_READY)) return false;
    hw_write(STICK_FIFO, first);
    hw_write(STICK_FIFO, second);
    return wait_for(STATUS_COMPLETE);
}

static bool receive_word(uint32_t *word) {
    if (!wait_for(STATUS_FIFO_READY)) return false;
    *word = hw_read(STICK_FIFO);
    return true;
}

// The CPU always takes 8 bytes. The bytes after the packet have no function.
static bool receive(uint32_t packet, uint32_t *first) {
    uint32_t second;
    start_packet(packet);
    return receive_word(first) && receive_word(&second) && wait_for(STATUS_COMPLETE);
}

static bool receive_sector(uint32_t destination) {
    start_packet(PACKET_READ_SECTOR);
    for (uint32_t end = destination + SECTOR_SIZE; destination < end; destination += 4) {
        uint32_t word;
        if (!receive_word(&word)) return false;
        hw_write(destination, word);
    }
    return wait_for(STATUS_COMPLETE);
}

// Returns false if the command ended in a different way.
static bool wait_for_interrupt(uint32_t wanted) {
    uint32_t interrupt;
    do {
        if (!receive(PACKET_GET_INTERRUPT, &interrupt)) return false;
    } while (!(interrupt & (wanted | INTERRUPT_LAST)));
    return interrupt & wanted;
}

static bool wait_for_stick(uint32_t unused) {
    (void)unused;
    return wait_for_interrupt(INTERRUPT_COMMAND_COMPLETE);
}

static bool read_sector(uint32_t index) {
    uint32_t sector = FIRST_SECTOR + index;
    // The high byte is first, so it is byte 3 of the first word.
    uint32_t first = READ_ONE_SECTOR | (sector >> 24) << 24;
    uint32_t second = (sector >> 16 & 0xFF) | (sector & 0xFF00) | (sector & 0xFF) << 16;
    if (!send(PACKET_SET_COMMAND, first, second)) return false;
    return wait_for(STATUS_INTERRUPT) && wait_for_interrupt(INTERRUPT_SECTOR_READY) &&
           receive_sector(BLOCK_BUFFER + index % SECTORS_PER_BLOCK * SECTOR_SIZE) &&
           wait_for_interrupt(INTERRUPT_COMMAND_COMPLETE);
}

// See docs/hardware/boot-rom.md#changes-that-we-make
static void repeat(bool (*step)(uint32_t), uint32_t argument) {
    if (step(argument)) return;
    hw_write(ERROR_CODE_ADDRESS, ERROR_MEMORY_STICK);
    while (!step(argument)) {}
    hw_write(ERROR_CODE_ADDRESS, BOOT_OK);
}

void stick_start(void) {
    uint32_t registers;
    start_controller();
    // The real ROM also ignores the result of these two packets.
    (void)send(PACKET_SELECT_REGISTERS, REGISTER_WINDOWS, 0);
    (void)receive(PACKET_READ_REGISTERS, &registers);
    repeat(wait_for_stick, 0);
}

void stick_read_block(uint32_t block) {
    for (uint32_t i = 0; i < SECTORS_PER_BLOCK; i++) repeat(read_sector, block * SECTORS_PER_BLOCK + i);
}
