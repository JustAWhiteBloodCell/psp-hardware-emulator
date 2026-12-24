#include "file.h"
#include "ge.h"

#define NAME_SIZE 16

struct header {
    char name[NAME_SIZE];
    uint32_t records;
    uint32_t words;
};

static uint32_t checksum;

/* The CRC-32 of zlib. */
static void add_to_checksum(const void *data, uint32_t size)
{
    const uint8_t *bytes = data;
    for (uint32_t i = 0; i < size; i++) {
        checksum ^= bytes[i];
        for (int bit = 0; bit < 8; bit++)
            checksum = checksum >> 1 ^ (checksum & 1 ? 0xEDB88320 : 0);
    }
}

static int write_part(const void *data, uint32_t size)
{
    add_to_checksum(data, size);
    return write_file(data, size);
}

int file_start(void)
{
    static const uint32_t start[] = {0x49444547, 0x00313056}; /* "GEDIV01" */
    return write_file(start, sizeof start);
}

int section_start(const char *name, uint32_t records, uint32_t words)
{
    struct header header;
    for (int i = 0; i < NAME_SIZE; i++) {
        header.name[i] = *name;
        name += *name != 0;
    }
    header.records = records;
    header.words = words;
    checksum = 0xFFFFFFFF;
    return write_part(&header, sizeof header);
}

int section_words(const uint32_t *words, uint32_t count)
{
    return write_part(words, count * sizeof *words);
}

int section_end(void)
{
    uint32_t result = ~checksum;
    return write_file(&result, sizeof result);
}

int file_end(void)
{
    return section_start("END", 0, 0) && section_end();
}
