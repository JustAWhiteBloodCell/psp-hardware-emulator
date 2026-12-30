#include "fake_stick.h"

#include <string.h>

#include "../src/hw.h"

#define MAX_BLOCKS 4
#define MAX_COMMANDS 64
#define BUSY_READS 3
#define SECTOR_WORDS 128

enum { READ_SECTOR = 2, READ_REGISTERS = 4, GET_INTERRUPT = 7, SELECT_REGISTERS = 8, SET_COMMAND = 9 };
enum { NO_ANSWER = 1 << 8, CRC_ERROR = 1 << 9, COMPLETE = 1 << 12, INTERRUPT = 1 << 13, FIFO_READY = 1 << 14 };
enum { REFUSED = 0x01, SECTOR_READY = 0x20, COMMAND_COMPLETE = 0x80 };

static uint32_t blocks[MAX_BLOCKS][1024];
static uint32_t commands[MAX_COMMANDS];
static uint32_t data[SECTOR_WORDS], windows, errors, interrupt, control;
static unsigned packet_count[16], command_count, words_left, position, start_packets, failures;
static unsigned code, busy, reset_reads;
static bool is_ready;
static enum fake_stick_error failure;

void fake_stick_reset(void) {
    memset(blocks, 0, sizeof blocks);
    memset(packet_count, 0, sizeof packet_count);
    command_count = words_left = start_packets = failures = busy = reset_reads = 0;
    windows = errors = 0;
    interrupt = COMMAND_COMPLETE;
    control = 0;
    is_ready = false;
}

void fake_stick_fail(enum fake_stick_error error, unsigned count) {
    failure = error;
    failures = count;
}

void fake_stick_set_start(unsigned packets) { start_packets = packets; }
unsigned fake_stick_packets(uint32_t number) { return packet_count[number]; }
unsigned fake_stick_commands(void) { return command_count; }
uint32_t fake_stick_sector(unsigned command) { return commands[command]; }
uint32_t fake_stick_windows(void) { return windows; }

void fake_stick_add_block(uint32_t number, struct fake_block block) {
    uint32_t start[5] = {block.load, block.size, block.entry, block.previous, block.first_word};
    if (number >= MAX_BLOCKS) fake_die("too many stick blocks", number);
    for (int i = 0; i < 1024; i++) blocks[number][i] = (i < 5 ? start[i] : (uint32_t)i / 128) ^ FAKE_CIPHER;
}

static void examine_power(void) {
    bool has_clocks = fake_get(0x1C100054) & 0x100 && fake_get(0x1C100050) & 0x400;
    if (!has_clocks || fake_get(0x1C10004C) & 0x100) fake_die("the stick controller does not operate", 0x1D20003C);
    if (!(fake_get(0x1C100078) & 0x10)) fake_die("the pins of the stick are off", 0x1C100078);
}

static void start_command(void) {
    // The bytes are the command, the count and the sector. The high byte is first.
    if ((data[0] & 0x00FFFFFF) != 0x00010020) fake_die("wrong stick command", data[0]);
    uint32_t sector = (data[0] >> 24 << 24) | (data[1] & 0xFF) << 16 | (data[1] & 0xFF00) | (data[1] >> 16 & 0xFF);
    if (command_count == MAX_COMMANDS) fake_die("too many stick commands", sector);
    commands[command_count++] = sector;
    interrupt = SECTOR_READY;
    if (!failures) return;
    if (failure == STICK_NO_ANSWER) errors = NO_ANSWER;
    if (failure == STICK_REFUSES) interrupt = COMMAND_COMPLETE | REFUSED;
    if (failure != STICK_CRC_ERROR) failures--;
}

static void load_sector(void) {
    uint32_t sector = commands[command_count - 1];
    if (interrupt != SECTOR_READY) fake_die("a sector without a command", sector);
    if (sector < 16 || sector >= 16 + MAX_BLOCKS * 8) fake_die("a sector outside the IPL", sector);
    memcpy(data, (uint32_t *)blocks + (sector - 16) * SECTOR_WORDS, sizeof data);
    interrupt = COMMAND_COMPLETE;
}

static void prepare_data(void) {
    memset(data, 0, sizeof data);
    if (code == READ_SECTOR) load_sector();
    if (code != GET_INTERRUPT) return;
    // The bytes after the packet are not 0, so that the ROM must ignore them.
    data[0] = start_packets ? 0xAAAAAA00 : 0xAAAAAA00 | interrupt;
    if (start_packets) start_packets--;
}

static void start_packet(uint32_t packet) {
    static const uint32_t known[] = {0x2200, 0x4008, 0x7001, 0x8004, 0x9007};
    bool is_known = false;
    for (int i = 0; i < 5; i++) is_known |= known[i] == packet;
    if (!is_known) fake_die("wrong stick packet", packet);
    if (words_left || !is_ready) fake_die("the stick controller is not ready", packet);
    code = packet >> 12;
    packet_count[code]++;
    errors = 0;
    position = 0;
    words_left = code == READ_SECTOR ? SECTOR_WORDS : 2;
    busy = BUSY_READS;
    prepare_data();
}

static void end_word(void) {
    position++;
    if (--words_left) return;
    if (code == SELECT_REGISTERS) windows = data[0];
    if (code == SET_COMMAND) start_command();
    if (code == READ_SECTOR && failures) {
        errors = CRC_ERROR;
        failures--;
    }
}

static void examine_word(bool is_from_stick) {
    if (!words_left || busy || is_from_stick != (code < SELECT_REGISTERS)) fake_die("wrong use of the stick FIFO", code);
}

uint32_t fake_stick_take_word(void) {
    examine_word(true);
    uint32_t word = data[position];
    end_word();
    return word;
}

void fake_stick_put_word(uint32_t value) {
    examine_word(false);
    data[position] = value;
    end_word();
}

static uint32_t read_status(void) {
    if (!words_left) return COMPLETE | errors | (interrupt ? INTERRUPT : 0);
    if (busy) busy--;
    return busy ? 0 : FIFO_READY;
}

static uint32_t read_control(void) {
    if (reset_reads && --reset_reads == 0) {
        control = 0x4000;
        is_ready = true;
    }
    return control;
}

uint32_t hw_read16(uint32_t address) {
    fake_count_read(address);
    if (address == 0x1D200038) return read_status();
    if (address == 0x1D20003C) return read_control();
    fake_die("unknown register of 16 bits", address);
    return 0;
}

void hw_write16(uint32_t address, uint32_t value) {
    if (address == 0x1D200030) {
        start_packet(value);
        return;
    }
    if (address != 0x1D20003C || value != 0x8000) fake_die("wrong write of 16 bits", address);
    examine_power();
    control = value;
    reset_reads = BUSY_READS;
}
