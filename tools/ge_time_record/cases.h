/* The cases of the measurement. README.md#measurements tells the question of each group. */
#ifndef CASES_H
#define CASES_H

#include <stdint.h>

enum kind {
    USUAL,
    NO_WORK,   /* an empty list */
    STALLS,    /* the program moves the stall address after each call */
    NO_PICTURE /* the LCD is off */
};

struct measured_case {
    char name[24];
    char unit[8];
    uint32_t work; /* units in one call */
    /* Adds the settings and the work to the list. */
    void (*make)(uint32_t first, uint32_t second);
    uint32_t first, second;
    enum kind kind;
};

struct part {
    const char *name;
    const struct measured_case *groups[6]; /* the last one is 0 */
    const char *const *names; /* if it is not 0, the part has only these cases */
    int changes_clock;
};

enum { PARTS = 5 };
extern const struct part parts[PARTS];

/* All cases of a file end with a case without a function. */
extern const struct measured_case command_cases[], vertex_cases[], light_cases[], shape_cases[],
    pixel_cases[], clear_cases[], picture_cases[], texture_cases[], cache_cases[], copy_cases[],
    scene_cases[];

/* The settings that more than one file uses. */
#define VERTICES_IN_CALL 1024
#define SHAPES_IN_CALL 512
#define FILL_PIXELS (SCREEN_WIDTH * SCREEN_HEIGHT)
#define TEXTURE_PIXELS (256 * 256)

#define TYPE_FLOAT POSITION(FLOAT)
#define TYPE_SCENE (COORDINATES(FLOAT) | NORMAL(FLOAT) | POSITION(FLOAT))
#define TYPE_SCREEN (SCREEN | POSITION(BITS_16))
#define TYPE_SCREEN_TEXTURE (TYPE_SCREEN | COORDINATES(BITS_16))

void make_commands(uint32_t number, uint32_t count);
void make_vertices(uint32_t type, uint32_t in_graphics_memory);
/* The kind is that of command 0x5F: the components and the type of the light. */
void put_lights(uint32_t lights, uint32_t kind);
void make_lit_sides(uint32_t lights, uint32_t side);
void make_sides(uint32_t side, uint32_t type);

enum pixel_setting {
    FLAT, BLENDED, DEPTH_PASSES, DEPTH_WRITES, DEPTH_FAILS, ALPHA_PASSES, ALPHA_FAILS,
    STENCIL_WRITES, COLOR_TEST_PASSES, DITHERED, WITH_MASK, WITH_LOGIC, COLORS_565, COLORS_5551
};
void put_pixel_setting(enum pixel_setting setting);
void make_fill(uint32_t setting, uint32_t unused);
void put_clear(uint32_t bits, uint32_t strip_width);
void make_clear(uint32_t bits, uint32_t strip_width);

/* The options of a texture. */
enum { LINEAR = 1, NOT_SWIZZLED = 2, IN_RAM = 4, TWO_LEVELS = 8, WITH_BLENDING = 16 };
enum texture_format { T565, T5551, T4444, T8888, T4, T8, T16, T32, DXT1, DXT3, DXT5 };
void put_texture(uint32_t format, uint32_t options);
void make_texture(uint32_t format, uint32_t options);
void make_palette(uint32_t blocks, uint32_t in_ram);
/* The invented bytes of all textures, palettes and copies. */
const void *texture_data(int in_ram);
void make_texture_data(void);

#endif
