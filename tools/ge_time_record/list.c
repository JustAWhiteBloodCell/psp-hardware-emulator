#include "list.h"
#include "ge.h"

enum { MOST_COMMANDS = 2 * MOST_CALLS + 0x1000, MOST_WORK = 0x1000, WORDS_AT_END = 4 };

struct part {
    uint32_t *commands;
    uint32_t used, most;
};

static uint32_t list_commands[MOST_COMMANDS] __attribute__((aligned(64)));
static uint32_t work_commands[MOST_WORK] __attribute__((aligned(64)));
static struct part list = {list_commands, 0, MOST_COMMANDS};
static struct part work = {work_commands, 0, MOST_WORK};
static struct part *current = &list;
static uint32_t settings;
static int is_too_long;

void command(enum command_number number, uint32_t argument)
{
    if (current->used == current->most) {
        is_too_long = 1;
        return;
    }
    current->commands[current->used++] = (uint32_t)number << 24 | (argument & 0xFFFFFF);
}

void command_float(enum command_number number, float value)
{
    union { float value; uint32_t bits; } both = {value};
    command(number, both.bits >> 8);
}

void command_vector(enum command_number number, float x, float y, float z)
{
    command_float(number, x);
    command_float(number + 1, y);
    command_float(number + 2, z);
}

static uint32_t high_bits(const void *address)
{
    return ge_address(address) >> 24 << 16;
}

void command_address(enum command_number number, const void *address, uint32_t stride)
{
    command(number, ge_address(address));
    command(number + 1, high_bits(address) | stride);
}

void command_with_base(enum command_number number, const void *address)
{
    command(BASE, high_bits(address));
    command(number, ge_address(address));
}

void command_matrix(enum command_number select, uint32_t first, int rows)
{
    command(select, first);
    for (int i = 0; i < 4 * rows; i++)
        command_float(select + 1, i / rows == i % rows ? 1 : 0);
}

static void put_switches(void)
{
    static const uint8_t zeros[] = {
        OFFSET, REGION_START, LIGHTING, LIGHT, LIGHT + 1, LIGHT + 2, LIGHT + 3, DEPTH_CLAMP,
        CULLING, TEXTURE, FOG, DITHER, BLENDING, ALPHA_TEST, DEPTH_TEST, STENCIL_TEST,
        SMOOTH_LINES, COLOR_TEST, LOGIC, SMOOTH_SHADING, REVERSED_NORMALS, VERTEX_COLORS,
        EMISSIVE, SPECULAR, AMBIENT_LIGHT, SEPARATE_SPECULAR, CULLING_ORDER, TEXTURE_OFFSET,
        TEXTURE_OFFSET + 1, TEXTURE_MAPPING, TEXTURE_MODE, TEXTURE_FILTER, TEXTURE_CLAMP,
        TEXTURE_LEVEL, TEXTURE_EFFECT, CLEAR_MODE, SCISSOR_START, DEPTH_FIRST, NO_DEPTH_WRITES,
        COLOR_MASK, ALPHA_MASK,
    };
    for (uint32_t i = 0; i < sizeof zeros; i++)
        command(zeros[i], 0);
}

static void put_buffers(void)
{
    uint32_t last = (SCREEN_HEIGHT - 1) << 10 | (SCREEN_WIDTH - 1);
    command_address(COLOR_BUFFER, graphics_memory() + COLORS, BUFFER_STRIDE);
    command_address(DEPTH_BUFFER, graphics_memory() + DEPTHS, BUFFER_STRIDE);
    command(PIXEL_FORMAT, 3);
    command(REGION_END, last);
    command(SCISSOR_END, last);
    command(DEPTH_LAST, 0xFFFF);
}

/* X and Y from -1 to 1 are the screen. */
static void put_transformation(void)
{
    command_matrix(WORLD_SELECT, 0, 3);
    command_matrix(VIEW_SELECT, 0, 3);
    command_matrix(PROJECTION_SELECT, 0, 4);
    command_vector(VIEWPORT_SCALE, SCREEN_WIDTH / 2, -SCREEN_HEIGHT / 2, 32767);
    command_vector(VIEWPORT_CENTER, 2048, 2048, 32767);
    command(SCREEN_X, (2048 - SCREEN_WIDTH / 2) * 16);
    command(SCREEN_Y, (2048 - SCREEN_HEIGHT / 2) * 16);
    command_float(TEXTURE_SCALE, 1);
    command_float(TEXTURE_SCALE + 1, 1);
}

static void put_material(void)
{
    command(AMBIENT, 0xFFFFFF);
    command(DIFFUSE, 0xFFFFFF);
    command(AMBIENT_ALPHA, 0xFF);
    command(AMBIENT_LIGHT_ALPHA, 0xFF);
    command_float(SPECULAR_POWER, 8);
}

void list_begin(void)
{
    list.used = 0;
    work.used = 0;
    current = &list;
    is_too_long = 0;
    put_switches();
    put_buffers();
    put_transformation();
    put_material();
    settings = list.used;
}

void work_begin(void)
{
    current = &work;
}

void work_end(void)
{
    command(RETURN, 0);
    current = &list;
    settings = list.used;
}

/* The target is the return at the end of the work. */
void work_calls(uint32_t count)
{
    for (uint32_t i = 0; i < count; i++)
        command_with_base(CALL, work_commands + WORDS_IN_CALL * count);
}

void list_calls(uint32_t calls)
{
    list.used = settings;
    is_too_long |= settings + WORDS_IN_CALL * calls + WORDS_AT_END > MOST_COMMANDS;
    for (uint32_t i = 0; i < calls; i++)
        command_with_base(CALL, work_commands);
    command(FINISH, 0);
    command(END, 0);
}

int list_is_correct(void)
{
    return !is_too_long;
}

const uint32_t *list_start(void)
{
    return list_commands;
}

const uint32_t *list_first_call(void)
{
    return list_commands + settings;
}

const uint32_t *list_end(void)
{
    return list_commands + list.used;
}
