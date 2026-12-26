#include "record.h"
#include "../vfpu_record/stream.h"

/* jr $24 and nop: runner.S puts the address of its next instruction into $24. */
#define RETURN 0x03000008
#define NO_EFFECT 0xE4
#define FIRST_RANDOM 4

static uint32_t before[VECTOR_WORDS] __attribute__((aligned(64)));
static uint32_t after[VECTOR_WORDS] __attribute__((aligned(64)));
static uint32_t memory[16] __attribute__((aligned(64)));
static uint32_t code[16] __attribute__((aligned(64)));

static void copy(uint32_t *to, const uint32_t *from, int count)
{
    for (int i = 0; i < count; i++)
        to[i] = from[i];
}

static uint32_t bits_of_float(int value)
{
    union { float number; uint32_t bits; } result = {(float)value};
    return result.bits;
}

/* Each register has a different value, so an incorrect register in a result is visible. */
static void make_usual_state(void)
{
    for (int i = 0; i < CONTROLS; i++)
        before[i] = i < VECTORS ? 0xA5000000 | i : bits_of_float(i);
    before[LINK] = 0;
    before[FPU_STATUS] = 0;
    for (int i = CONTROLS; i < VECTOR_WORDS; i++)
        before[i] = i < CONTROLS + FIRST_RANDOM ? 0 : 0x3F800000 | i;
    before[CONTROLS] = NO_EFFECT;
    before[CONTROLS + 1] = NO_EFFECT;
}

static void prepare(const struct one_case *one)
{
    make_usual_state();
    for (int i = 0; i < MOST_CHANGES && one->changes[i].place_and_1 != 0; i++)
        before[one->changes[i].place_and_1 - 1] = one->changes[i].value;
    copy(memory, before + MEMORY, MEMORY_WORDS);
    copy(code, one->code, CODE_WORDS);
    code[CODE_WORDS] = RETURN;
    code[CODE_WORDS + 1] = 0;
    use_new_code();
}

static int write_case(const struct one_case *one, uint32_t kind)
{
    uint32_t words = kind == VECTOR ? VECTOR_WORDS : SCALAR_WORDS;
    prepare(one);
    run_case(before, after, code, kind, memory);
    copy(after + MEMORY, memory, MEMORY_WORDS);
    return put(code, CODE_WORDS) && put(before, words) && put(after, words);
}

int write_start(uint32_t firmware)
{
    static struct { char magic[8]; uint32_t version, firmware; } start = {"PSPCASE", 1, 0};
    start.firmware = firmware;
    return write_file(&start, sizeof start);
}

int write_group(const struct group *group)
{
    start_part();
    /* The name, the kind and the count */
    if (!put((const uint32_t *)group, 6))
        return 0;
    for (uint32_t i = 0; i < group->count; i++)
        if (!write_case(&group->cases[i], group->kind))
            return 0;
    return end_part();
}

int write_end(void)
{
    static const struct group end = {"END", SCALAR, 0, 0};
    return write_group(&end);
}
