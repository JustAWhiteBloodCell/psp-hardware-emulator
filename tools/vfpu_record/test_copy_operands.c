/* Runs record.c without a PSP, for test_recording.py. */
#include <stdio.h>
#include <string.h>
#include "output.h"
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

static int write_recording(uint32_t most)
{
    int is_good = write_start(0x01050001);
    for (int i = 0; i < section_count && is_good; i++)
        is_good = write_section(&sections[i], most);
    return is_good && write_end();
}

static int show_path(const char *program, const char *file)
{
    char path[MOST_PATH];
    if (!output_path(path, program, file))
        return 0;
    return puts(path) >= 0;
}

/* Arguments: "full", "short" or "path PROGRAM FILE". */
int main(int count, char **arguments)
{
    int is_good = 0;
    if (count == 4)
        is_good = show_path(arguments[2], arguments[3]);
    else if (count == 2)
        is_good = write_recording(strcmp(arguments[1], "short") == 0 ? SHORT_COUNT : FULL_COUNT);
    return is_good ? 0 : 1;
}
