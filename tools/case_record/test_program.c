/* Runs record.c without a PSP, for test_cases.py. The invented CPU adds 1 to $2 and to one word of
 * the memory, and it changes one VFPU register if the case can use the VFPU. */
#include <stdio.h>
#include <string.h>
#include "../vfpu_record/stream.h"
#include "record.h"

static uint32_t new_code_count;

int write_file(const void *data, uint32_t size)
{
    return fwrite(data, 1, size, stdout) == size;
}

void use_new_code(void)
{
    new_code_count++;
}

void run_case(const uint32_t *before, uint32_t *after, const uint32_t *code, uint32_t kind,
              uint32_t *memory)
{
    static uint32_t runs;
    int words = kind == VECTOR ? VECTOR_WORDS : SCALAR_WORDS;
    int can_return = code[CODE_WORDS] == 0x03000008 && code[CODE_WORDS + 1] == 0;

    memcpy(after, before, words * sizeof *after);
    after[GENERAL]++;
    memory[1]++;
    if (kind == VECTOR)
        after[VECTORS + 5] = 7;
    /* A wrong count or a wrong end of the code is visible in the file. */
    if (!can_return || new_code_count != ++runs)
        after[HI] = 0xBAD;
}

int main(void)
{
    int is_good = write_start(0x01050001);
    for (int i = 0; i < group_count && is_good; i++)
        is_good = write_group(&groups[i]);
    return is_good && write_end() ? 0 : 1;
}
