#include "measure.h"
#include "ge.h"
#include "list.h"
#include "stream.h"
#include "vertices.h"

enum {
    SIZES = 4,
    REPEATS = 5,
    LARGEST = 1 << (SIZES - 1), /* the calls of the largest size, if the smallest one has 1 */
    SMALLEST_TIME = 500,        /* microseconds, so one step of the clock is 0.2 % */
    MOST_WITHOUT_GROWTH = 32,   /* the calls that show if the work needs time */
    LEAST_GROWTH = 10,          /* microseconds. An interrupt can take this time */
};

struct record {
    char name[24];
    char unit[8];
    uint32_t work, cpu, bus, has_picture, pixel;
    uint32_t calls[SIZES];
    struct list_time times[REPEATS][SIZES];
};

static const struct measured_case *const all_groups[] = {
    command_cases, vertex_cases, light_cases, shape_cases, pixel_cases, clear_cases, texture_cases,
    cache_cases, copy_cases, scene_cases,
};

static int is_equal(const char *text, const char *other)
{
    while (*text != 0 && *text == *other) {
        text++;
        other++;
    }
    return *text == *other;
}

const struct part *find_part(const char *name)
{
    for (int i = 0; i < PARTS; i++)
        if (is_equal(name, parts[i].name))
            return &parts[i];
    return 0;
}

static const struct measured_case *find_case(const char *name)
{
    for (uint32_t i = 0; i < sizeof all_groups / sizeof all_groups[0]; i++)
        for (const struct measured_case *found = all_groups[i]; found->make != 0; found++)
            if (is_equal(name, found->name))
                return found;
    return 0;
}

static int run(const struct measured_case *measured, uint32_t calls, struct list_time *time)
{
    list_calls(calls);
    if (!list_is_correct() || !vertices_are_correct())
        return 0;
    const uint32_t *stall = measured->kind == STALLS ? list_first_call() : 0;
    return ge_run(list_start(), list_end(), stall, WORDS_IN_CALL, time);
}

/* Each case starts with the same colors and depths. */
static int clear_buffers(void)
{
    static const struct measured_case clear = {.name = "clear", .make = make_clear};
    struct list_time unused;
    list_begin();
    vertices_clear();
    make_clear(7, SCREEN_WIDTH);
    return run(&clear, 1, &unused);
}

/* Finds the calls for the smallest size. If more calls need no more time, more work is useless.
 * This is so in an emulator whose lists take no time. */
static uint32_t find_calls(const struct measured_case *measured)
{
    struct list_time first, time;
    if (!run(measured, 1, &first))
        return 0;
    time = first;
    for (uint32_t calls = 1;; calls *= 2) {
        if (calls > 1 && !run(measured, calls, &time))
            return 0;
        if (time.finish >= SMALLEST_TIME || LARGEST * calls == MOST_CALLS)
            return calls;
        if (calls == MOST_WITHOUT_GROWTH && time.finish < first.finish + LEAST_GROWTH)
            return 1;
    }
}

static int select_calls(const struct measured_case *measured, uint32_t calls[SIZES])
{
    if (measured->kind == NO_WORK)
        return 1;
    uint32_t smallest = find_calls(measured);
    for (int size = 0; size < SIZES; size++)
        calls[size] = smallest << size;
    return smallest != 0;
}

/* Each repeat starts with a different size, so a slow change of the console does not look like a
 * cost. */
static int measure_times(const struct measured_case *measured, struct record *record)
{
    for (int repeat = 0; repeat < REPEATS; repeat++)
        for (int i = 0; i < SIZES; i++) {
            int size = (i + repeat) % SIZES;
            if (!run(measured, record->calls[size], &record->times[repeat][size]))
                return 0;
        }
    return 1;
}

static void copy_text(char *target, const char *text, uint32_t size)
{
    for (uint32_t i = 0; i < size; i++)
        target[i] = text[i];
}

static int write_record(const struct record *record)
{
    start_part();
    return put((const uint32_t *)record, sizeof *record / 4) && end_part();
}

/* The pixel (1, 1) shows that the case drew what we think. */
static uint32_t read_pixel(void)
{
    volatile uint32_t *pixels = (volatile uint32_t *)(graphics_memory() + COLORS);
    return pixels[BUFFER_STRIDE + 1];
}

static int measure_case(const struct measured_case *measured)
{
    static struct record record;
    record = (struct record){.work = measured->work, .has_picture = measured->kind != NO_PICTURE};
    copy_text(record.name, measured->name, sizeof record.name);
    copy_text(record.unit, measured->unit, sizeof record.unit);
    read_clock(&record.cpu, &record.bus);
    show_case(measured->name);
    if (!clear_buffers())
        return 0;
    list_begin();
    vertices_clear();
    measured->make(measured->first, measured->second);
    if (!show_picture(record.has_picture))
        return 0;
    int is_complete = select_calls(measured, record.calls) && measure_times(measured, &record);
    show_picture(1);
    record.pixel = read_pixel();
    return is_complete && write_record(&record);
}

static int measure_cases(const struct part *part)
{
    for (int i = 0; part->groups[i] != 0; i++)
        for (const struct measured_case *found = part->groups[i]; found->make != 0; found++)
            if (!measure_case(found))
                return 0;
    for (const char *const *name = part->names; name != 0 && *name != 0; name++) {
        const struct measured_case *found = find_case(*name);
        if (found == 0 || !measure_case(found))
            return 0;
    }
    return 1;
}

/* The console can refuse a clock. The file then does not have its cases. */
static int measure_clocks(const struct part *part)
{
    static const uint32_t clocks[][2] = {{222, 111}, {333, 166}, {333, 111}, {222, 166}};
    for (int i = 0; i < 4; i++)
        if (set_clock(clocks[i][0], clocks[i][1]) && !measure_cases(part))
            return 0;
    return 1;
}

static int write_start(uint32_t firmware, uint32_t graphics_memory_size)
{
    /* "PSPGETM" and the version of the format */
    const uint32_t start[] = {0x47505350, 0x004D5445, 1, firmware, graphics_memory_size};
    return write_file(start, sizeof start);
}

int measure_part(const struct part *part, uint32_t firmware, uint32_t graphics_memory_size)
{
    static const struct record end = {.name = "END"};
    make_texture_data();
    return write_start(firmware, graphics_memory_size)
        && (part->changes_clock ? measure_clocks(part) : measure_cases(part)) && write_record(&end);
}
