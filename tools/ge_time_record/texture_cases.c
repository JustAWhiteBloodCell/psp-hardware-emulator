/* Groups F, G, H and I: textures, their cache, palettes and copies. */
#include "cases.h"
#include "ge.h"
#include "list.h"
#include "vertices.h"

enum { LOADS_IN_CALL = 512, COPIES_IN_CALL = 4, COPY_PIXELS = 256 * 32 };

static uint32_t ram_data[TEXTURE_BYTES / 4] __attribute__((aligned(64)));
static uint32_t ram_target[COPY_BYTES / 4] __attribute__((aligned(64)));

/* All formats use the same invented bytes. */
void make_texture_data(void)
{
    uint32_t *vram_data = (uint32_t *)(graphics_memory() + TEXTURES);
    uint32_t number = 0x2545F491;
    for (uint32_t i = 0; i < TEXTURE_BYTES / 4; i++) {
        number ^= number << 13;
        number ^= number >> 17;
        number ^= number << 5;
        ram_data[i] = number;
        vram_data[i] = number;
    }
}

const void *texture_data(int in_ram)
{
    return in_ram ? (const void *)ram_data : graphics_memory() + TEXTURES;
}

static void put_palette(uint32_t blocks, int in_ram)
{
    command_address(PALETTE_ADDRESS, texture_data(in_ram), 0);
    command(PALETTE_FORMAT, 0xFF << 8 | 3); /* 32 bits */
    command(PALETTE_LOAD, blocks);
}

void put_texture(uint32_t format, uint32_t options)
{
    const uint8_t *data = texture_data((options & IN_RAM) != 0);
    int has_levels = (options & TWO_LEVELS) != 0;
    put_palette(32, 0);
    command(TEXTURE, 1);
    command(TEXTURE_MODE, has_levels << 16 | !(options & NOT_SWIZZLED));
    command(TEXTURE_FORMAT, format);
    command(TEXTURE_FILTER, options & LINEAR ? 0x101 : 0);
    for (int level = 0; level <= has_levels; level++) {
        uint32_t address = ge_address(data + level * TEXTURE_SIDE * TEXTURE_SIDE * 4);
        command(TEXTURE_ADDRESS + level, address);
        command(TEXTURE_STRIDE + level, address >> 24 << 16 | TEXTURE_SIDE >> level);
        command(TEXTURE_SIZE + level, (8 - level) << 8 | (8 - level));
    }
    if (has_levels) {
        command(TEXTURE_FILTER, 0x107);
        command(TEXTURE_LEVEL, 8 << 16 | 1); /* always the middle between the two levels */
    }
    if (options & WITH_BLENDING)
        put_pixel_setting(BLENDED);
    command(CLEAR_CACHE, 0);
}

static void put_texture_corner(uint32_t place, float side, float texels, uint32_t end)
{
    struct corner corner = {(place % 16 + end) * side, (place / 16 + end) * side, 0,
                            end * texels, end * texels};
    vertex(corner);
}

/* Rectangles with 65,536 pixels together. The step is the number of texels between two pixels. */
static void draw_texture(uint32_t rectangles_in_line, uint32_t side, uint32_t texels)
{
    uint32_t count = rectangles_in_line * rectangles_in_line;
    vertices_begin(TYPE_SCREEN_TEXTURE, 0);
    for (uint32_t i = 0; i < count; i++) {
        uint32_t place = i / rectangles_in_line * 16 + i % rectangles_in_line;
        put_texture_corner(place, side, texels, 0);
        put_texture_corner(place, side, texels, 1);
    }
    work_begin();
    draw_vertices(RECTANGLES, 2 * count);
    work_end();
}

void make_texture(uint32_t format, uint32_t options)
{
    put_texture(format, options);
    draw_texture(1, 256, 256);
}

static void make_steps(uint32_t step, uint32_t unused)
{
    (void)unused;
    put_texture(T8888, 0);
    draw_texture(step, 256 / step, 256);
}

/* The rectangle shows only the first texels. */
static void make_small_texture(uint32_t texels, uint32_t unused)
{
    (void)unused;
    put_texture(T8888, 0);
    draw_texture(1, 256, texels);
}

/* The same pixels as vertical strips. */
static void make_strips(uint32_t width, uint32_t unused)
{
    (void)unused;
    put_texture(T8888, 0);
    vertices_begin(TYPE_SCREEN_TEXTURE, 0);
    for (uint32_t x = 0; x < 256; x += width) {
        struct corner first = {x, 0, 0, x, 0}, last = {x + width, 256, 0, x + width, 256};
        vertex(first);
        vertex(last);
    }
    work_begin();
    draw_vertices(RECTANGLES, 2 * 256 / width);
    work_end();
}

void make_palette(uint32_t blocks, uint32_t in_ram)
{
    put_palette(blocks, in_ram);
    work_begin();
    for (int i = 0; i < LOADS_IN_CALL; i++)
        command(PALETTE_LOAD, blocks);
    work_end();
}

/* The locations of a copy. */
enum { FROM_RAM = 1, TO_RAM = 2, PIXELS_16_BITS = 4, NARROW = 8, WIDE = 16 };

static uint32_t copy_width(uint32_t options)
{
    if (options & NARROW)
        return 16;
    return options & WIDE ? 512 : 256;
}

static void make_copies(uint32_t options, uint32_t unused)
{
    (void)unused;
    uint32_t width = copy_width(options), height = COPY_PIXELS / width;
    uint32_t stride = options & NARROW ? 32 : width;
    const void *target = options & TO_RAM ? (void *)ram_target : graphics_memory() + COPIES;
    command_address(COPY_SOURCE, texture_data(options & FROM_RAM), stride);
    command_address(COPY_TARGET, target, stride);
    command(COPY_SOURCE_PLACE, 0);
    command(COPY_TARGET_PLACE, 0);
    command(COPY_SIZE, (height - 1) << 10 | (width - 1));
    work_begin();
    for (int i = 0; i < COPIES_IN_CALL; i++)
        command(COPY_START, !(options & PIXELS_16_BITS));
    command(WAIT_FOR_COPY, 0);
    work_end();
}

#define TEXTURED(name, format, options) \
    {name, "pixel", TEXTURE_PIXELS, make_texture, format, options, 0}
#define PIXEL(name, make, value) {name, "pixel", TEXTURE_PIXELS, make, value, 0, 0}
#define PALETTE(name, blocks, in_ram) {name, "load", LOADS_IN_CALL, make_palette, blocks, in_ram, 0}
#define COPIED(name, options) \
    {name, "pixel", COPIES_IN_CALL * COPY_PIXELS, make_copies, options, 0, 0}

const struct measured_case texture_cases[] = {
    TEXTURED("565", T565, 0),
    TEXTURED("5551", T5551, 0),
    TEXTURED("4444", T4444, 0),
    TEXTURED("8888", T8888, 0),
    TEXTURED("index 4", T4, 0),
    TEXTURED("index 8", T8, 0),
    TEXTURED("index 16", T16, 0),
    TEXTURED("index 32", T32, 0),
    TEXTURED("DXT1", DXT1, 0),
    TEXTURED("DXT3", DXT3, 0),
    TEXTURED("DXT5", DXT5, 0),
    TEXTURED("8888 linear", T8888, LINEAR),
    TEXTURED("index 4 linear", T4, LINEAR),
    TEXTURED("index 8 linear", T8, LINEAR),
    TEXTURED("DXT1 linear", DXT1, LINEAR),
    TEXTURED("8888, two levels", T8888, TWO_LEVELS),
    TEXTURED("8888 not swizzled", T8888, NOT_SWIZZLED),
    TEXTURED("index 8 not swizzled", T8, NOT_SWIZZLED),
    TEXTURED("8888 in RAM", T8888, IN_RAM),
    TEXTURED("index 8 in RAM", T8, IN_RAM),
    TEXTURED("8888 blended", T8888, WITH_BLENDING),
    {.make = 0},
};

const struct measured_case cache_cases[] = {
    {"clear of the cache", "command", 1024, make_commands, CLEAR_CACHE, 1024, 0},
    PIXEL("texels in the cache", make_small_texture, 32),
    PIXEL("step 2 texels", make_steps, 2),
    PIXEL("step 4 texels", make_steps, 4),
    PIXEL("step 8 texels", make_steps, 8),
    PIXEL("step 16 texels", make_steps, 16),
    PIXEL("strips of 64 pixels", make_strips, 64),
    PIXEL("strips of 16 pixels", make_strips, 16),
    {.make = 0},
};

const struct measured_case copy_cases[] = {
    PALETTE("palette 1", 1, 0),
    PALETTE("palette 8", 8, 0),
    PALETTE("palette 32", 32, 0),
    PALETTE("palette 1 from RAM", 1, 1),
    PALETTE("palette 32 from RAM", 32, 1),
    COPIED("copy VRAM to VRAM", 0),
    COPIED("copy RAM to VRAM", FROM_RAM),
    COPIED("copy VRAM to RAM", TO_RAM),
    COPIED("copy RAM to RAM", FROM_RAM | TO_RAM),
    COPIED("copy 16 bits", PIXELS_16_BITS),
    COPIED("copy 16 bits from RAM", FROM_RAM | PIXELS_16_BITS),
    COPIED("copy, 16 wide", NARROW),
    COPIED("copy, 512 wide", WIDE),
    {.make = 0},
};
