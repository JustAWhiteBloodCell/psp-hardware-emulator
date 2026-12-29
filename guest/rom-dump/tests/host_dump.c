/* Runs the dump on the host with an invented boot ROM and an invented stick.
 * Arguments: the fault, the file of the boot ROM, and the file of the stick, which it changes.
 * It writes the result, and then each sector that the program wrote. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../../ipl/src/hw.h"
#include "../src/dump.h"
#include "../src/port.h"

enum { ROM = 0x1FC00000, ROM_SIZE = 0x1000, SECTOR = 512, MOST_SECTORS = 8192 };
/* The shared RAM. Only its first two words are important. */
enum { CONSOLE_STOPS = 9, SHARED = 0x1FD00000, HIGH = 0x03000000, FIRST_SECTOR_OF_PARTITION = 454 };
enum { PACKET = 0x1D200030, FIFO = 0x1D200034, STATUS = 0x1D200038, CONTROL = 0x1D20003C };
enum { READ_DATA = 2, GET_INT = 7, COMMAND = 9, WRITE_DATA = 13 };
enum { REFUSED = 0x01, NEEDS_DATA = 0x20, ERROR = 0x40, COMPLETE = 0x80 };
enum { NO_ANSWER = 1 << 8, WRONG_CRC = 1 << 9, READY = 1 << 12, HAS_INT = 1 << 13, HAS_FIFO = 1 << 14 };
enum { TICKS_FOR_EACH_READ = 1 << 20 };

static const char *fault;
static uint8_t rom[ROM_SIZE], stick[MOST_SECTORS * SECTOR], fifo[SECTOR];
static uint32_t sectors, rom_reads, ticks, code, size, at, interrupt = COMPLETE, command, sector;
static uint32_t writes[256], write_count, shared[2] = {0x12345678, 0x9ABCDEF0};

static bool is(const char *name)
{
	return !strcmp(fault, name);
}

static void stop(const char *text, uint32_t value)
{
	printf("FAULT %s %x\n", text, value);
	exit(EXIT_SUCCESS);
}

static void start_command(void)
{
	command = fifo[0];
	sector = (uint32_t)fifo[3] << 24 | fifo[4] << 16 | fifo[5] << 8 | fifo[6];
	if (is("high") && sector >= HIGH)
		sector -= HIGH;
	if (fifo[1] != 0 || fifo[2] != 1 || (command != 0x20 && command != 0x21))
		stop("the command", command);
	interrupt = NEEDS_DATA;
	if (sector >= sectors)
		interrupt = COMPLETE | REFUSED;
	else if (command == 0x21 && is("protected"))
		interrupt = COMPLETE | ERROR | REFUSED;
	else if (command == 0x20 && is("no-read") && sector)
		interrupt = COMPLETE | ERROR;
}

static void end_packet(void)
{
	if (code == COMMAND) {
		start_command();
	} else if (code == READ_DATA) {
		interrupt = COMPLETE;
	} else if (code == WRITE_DATA) {
		writes[write_count++ % 256] = sector;
		interrupt = is("no-write") && write_count == 6 ? COMPLETE | ERROR : COMPLETE;
		memcpy(stick + sector * SECTOR, fifo, SECTOR);
		if (is("wrong-write") && write_count == 11)
			stick[sector * SECTOR + 0x27] ^= 1;
	}
	code = 0;
}

static void start_packet(uint32_t value)
{
	if (code)
		stop("a packet during a packet", value);
	code = value >> 12;
	size = value & 0x3FF;
	at = 0;
	memset(fifo, 0, sizeof fifo);
	if (is("silent"))
		code = 0;
	else if (code == GET_INT && size == 1)
		fifo[0] = interrupt;
	else if (code == READ_DATA && size == SECTOR && command == 0x20 && interrupt == NEEDS_DATA)
		memcpy(fifo, stick + sector * SECTOR, SECTOR);
	else if (!(code == COMMAND && size == 7)
	         && !(code == WRITE_DATA && size == SECTOR && command == 0x21 && interrupt == NEEDS_DATA))
		stop("the packet", value);
}

static uint32_t status(void)
{
	uint32_t error = is("silent") ? NO_ANSWER : is("crc") ? WRONG_CRC : 0;

	if (is("never-ready"))
		return 0;
	if (is("no-end") && command == 0x21 && !code && interrupt == COMPLETE)
		return READY;
	return error | (code ? HAS_FIFO : READY) | (interrupt ? HAS_INT : 0);
}

uint32_t hw_read(uint32_t address)
{
	uint32_t word;

	if (address == SHARED || address == SHARED + 4)
		return is("moved") ? 0 : is("no-ram") ? ~0u : shared[(address - SHARED) / 4];
	if (address == ROM && is("mirror"))
		return shared[0];
	if (address >= ROM && address < ROM + ROM_SIZE) {
		memcpy(&word, rom + address - ROM, 4);
		return word ^ (is("rom-changes") && rom_reads++ == 1500);
	}
	if (address != FIFO)
		return 0;
	if (code != GET_INT && code != READ_DATA)
		stop("a read of the FIFO", code);
	memcpy(&word, fifo + at, 4);
	at += 4;
	if (at >= size && at % 8 == 0)
		end_packet();
	return word;
}

void hw_write(uint32_t address, uint32_t value)
{
	if ((address == SHARED || address == SHARED + 4) && !is("moved") && !is("no-ram"))
		shared[(address - SHARED) / 4] = value;
	if (address != FIFO)
		return;
	if (code != COMMAND && code != WRITE_DATA)
		stop("a write to the FIFO", code);
	memcpy(fifo + at, &value, 4);
	at += 4;
	if (at >= size && at % 8 == 0)
		end_packet();
}

void hw_sync(void)
{
}

uint32_t port_read_16(uint32_t address)
{
	ticks += TICKS_FOR_EACH_READ;
	return address == STATUS ? status() : 0;
}

void port_write_16(uint32_t address, uint32_t value)
{
	if (address == PACKET)
		start_packet(value);
	else if (address != CONTROL)
		stop("the register", address);
}

uint32_t port_ticks(void)
{
	return ticks += TICKS_FOR_EACH_READ;
}

static uint32_t load(const char *name, uint8_t *to, uint32_t most)
{
	FILE *file = fopen(name, "rb");
	uint32_t count;

	if (!file)
		exit(EXIT_FAILURE);
	count = fread(to, 1, most, file);
	fclose(file);
	return count;
}

int main(int count, char **arguments)
{
	FILE *file;
	int result;

	if (count != 4)
		return EXIT_FAILURE;
	fault = arguments[1];
	load(arguments[2], rom, sizeof rom);
	sectors = load(arguments[3], stick, sizeof stick) / SECTOR;
	if (is("high"))
		stick[FIRST_SECTOR_OF_PARTITION + 3] = HIGH >> 24;
	dump_read();
	result = dump_open();
	if (!result && is("stops"))
		result = CONSOLE_STOPS;
	else if (!result)
		result = dump_finish(dump_examine());
	printf("%d", result);
	if (shared[0] != 0x12345678 || shared[1] != 0x9ABCDEF0)
		stop("the shared RAM", shared[0]);
	for (uint32_t i = 0; i < write_count; i++)
		printf(" %x", writes[i]);
	puts("");
	file = fopen(arguments[3], "wb");
	fwrite(stick, SECTOR, sectors, file);
	return fclose(file);
}
