#include "stream.h"

#define BUFFER_WORDS 0x4000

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

void start_part(void)
{
    if (crc_table[1] == 0)
        make_crc_table();
    checksum = 0xFFFFFFFF;
}

int put(const uint32_t *words, uint32_t count)
{
    for (uint32_t i = 0; i < count; i++) {
        buffer[used++] = words[i];
        if (used == BUFFER_WORDS && !flush())
            return 0;
    }
    return 1;
}

int end_part(void)
{
    if (!flush())
        return 0;
    uint32_t value = ~checksum;
    return write_file(&value, sizeof value);
}
