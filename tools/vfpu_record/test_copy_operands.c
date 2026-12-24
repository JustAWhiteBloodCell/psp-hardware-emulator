/* Runs record.c without a PSP, for test_recording.py. */
#include <stdio.h>
#include <string.h>
#include "record.h"

static void copy_operands(const uint32_t *operands, uint32_t *results)
{
    memcpy(results, operands, MOST_OUTPUTS * sizeof *results);
}

const struct section sections[] = {
#define SECTION(id, name, word, S, T, D, condition, kind, base, step, count, inputs, outputs) \
    {{name, word, kind, base, step, count, inputs, outputs, S, T, D, condition}, copy_operands},
#include "sections.def"
};

const int section_count = sizeof(sections) / sizeof(sections[0]);

int write_file(const void *data, uint32_t size)
{
    return fwrite(data, 1, size, stdout) == size;
}

int main(void)
{
    int is_good = write_start(0x01050001);
    for (int i = 0; i < section_count && is_good; i++)
        is_good = write_section(&sections[i]);
    return is_good && write_end() ? 0 : 1;
}
