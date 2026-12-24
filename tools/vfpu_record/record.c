#include "record.h"

#define BUFFER_WORDS 0x4000

static const uint32_t cases[CASE_COUNT] = {
    0x00000000, 0x80000000, 0x00000001, 0x80000001, 0x00400000, 0x80400000,
    0x007FFFFF, 0x807FFFFF, 0x00800000, 0x80800000, 0x00800001, 0x01000000,
    0x3E800000, 0x3EFFFFFF, 0x3F000000, 0xBF000000, 0x3F000001, 0x3F7FFFFF,
    0x3F800000, 0xBF800000, 0x3F800001, 0xBF800001, 0x3FFFFFFF, 0x40000000,
    0xC0000000, 0x40400000, 0xC0400000, 0x40800000, 0xC0800000, 0x4B000000,
    0x4B7FFFFF, 0x4B800000, 0x42FC0000, 0x42FE0000, 0x42FFFFFF, 0x43000000,
    0xC2FC0000, 0xC2FE0000, 0xC3000000, 0xC3150000, 0x7F000000, 0x7F7FFFFF,
    0xFF7FFFFF, 0x7F800000, 0xFF800000, 0x7F800001, 0xFFC00000, 0x7FFFFFFF,
};

static uint32_t buffer[BUFFER_WORDS] __attribute__((aligned(64)));
static uint32_t used;
static uint32_t checksum;
static uint32_t crc_table[256];

static void make_crc_table(void)
{
    for (uint32_t i = 0; i < 256; i++) {
        uint32_t value = i;
        for (int bit = 0; bit < 8; bit++)
            value = value >> 1 ^ (value & 1 ? 0xEDB88320 : 0);
        crc_table[i] = value;
    }
}

/* Adds the buffer to the checksum and empties it. */
static int flush(void)
{
    const uint8_t *bytes = (const uint8_t *)buffer;
    uint32_t size = used * 4;
    for (uint32_t i = 0; i < size; i++)
        checksum = checksum >> 8 ^ crc_table[(checksum ^ bytes[i]) & 0xFF];
    used = 0;
    if (size == 0)
        return 1;
    return write_file(buffer, size);
}

static int put(const uint32_t *words, uint32_t count)
{
    for (uint32_t i = 0; i < count; i++) {
        buffer[used++] = words[i];
        if (used == BUFFER_WORDS && !flush())
            return 0;
    }
    return 1;
}

/* recording.py has the same function. */
static uint32_t mix(uint32_t value)
{
    value = (value ^ value >> 16) * 0x85EBCA6B;
    value = (value ^ value >> 13) * 0xC2B2AE35;
    return value ^ value >> 16;
}

static uint32_t bits_of_fraction(uint32_t value)
{
    union { float number; uint32_t bits; } result = {(float)value / 8388608.0f};
    return result.bits;
}

static uint32_t operand(const struct header *header, uint32_t number)
{
    if (header->kind == CASE)
        return cases[number];
    if (header->kind == RANDOM)
        return header->base | (mix(number + 1) & header->step);
    uint32_t value = header->base + number * header->step + (mix(number) & (header->step - 1));
    return header->kind == FIXED ? bits_of_fraction(value) : value;
}

static int write_results(const struct section *section)
{
    static uint32_t operands[MOST_INPUTS] __attribute__((aligned(16)));
    static uint32_t results[MOST_OUTPUTS] __attribute__((aligned(16)));
    const struct header *header = &section->header;
    for (uint32_t i = 0; i < MOST_INPUTS; i++)
        operands[i] = 0;
    for (uint32_t index = 0; index < header->count; index++) {
        for (uint32_t lane = 0; lane < header->inputs; lane++)
            operands[lane] = operand(header, index * header->inputs + lane);
        section->run(operands, results);
        if (!put(results, header->outputs))
            return 0;
    }
    return 1;
}

static int write_checksum(void)
{
    if (!flush())
        return 0;
    uint32_t value = ~checksum;
    return write_file(&value, sizeof value);
}

int write_start(uint32_t firmware)
{
    static struct { char magic[8]; uint32_t version, firmware; } start = {"VFPUREC", 1, 0};
    make_crc_table();
    start.firmware = firmware;
    return write_file(&start, sizeof start);
}

int write_section(const struct section *section, uint32_t most)
{
    struct section part = *section;
    if (part.header.count > most)
        part.header.count = most;
    checksum = 0xFFFFFFFF;
    if (!put((const uint32_t *)&part.header, sizeof part.header / 4))
        return 0;
    if (part.header.kind == CASE && !put(cases, part.header.count))
        return 0;
    return write_results(&part) && write_checksum();
}

int write_end(void)
{
    static const struct section end = {{.name = "END"}, 0};
    return write_section(&end, FULL_COUNT);
}
