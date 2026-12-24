/* README.md#sections tells what each section measures. */
#include "record.h"
#include "file.h"
#include "ge.h"
#include "list.h"

#define MOST_POINTS 0x8000
#define PARTS 0x8000   /* the numbers with 16 bits from 1 to 2 */
#define SHARE 16       /* the short run has one of these */
#define STEPS 16       /* the pixels have 16 steps */
#define TILE 16        /* the pixels for one location, in the two directions */
#define TILES (SIDE / TILE)
#define EDGE_COLUMN (SIDE / 2)
#define EDGE_SCALE 4096.0f
/* The distance from the start of a pixel. It is far from the start and from the center. */
#define IN_PIXEL 0.25f
#define DEPTH_WORDS 5

static struct vertex vertices[MOST_POINTS] __attribute__((aligned(64)));
static uint32_t results[DEPTH_WORDS * MOST_POINTS];
static uint32_t seed;

/* The last step of MurmurHash3. */
static uint32_t random_bits(void)
{
    uint32_t value = ++seed;
    value = (value ^ value >> 16) * 0x85EBCA6B;
    value = (value ^ value >> 13) * 0xC2B2AE35;
    return value ^ value >> 16;
}

static float between(float low, float high)
{
    return shorten(low + (high - low) * ((float)(random_bits() >> 8) / 0x1000000));
}

/* 1 to 2, times a power of 2 from 1/4 to 4. */
static float any_w(void)
{
    uint32_t exponent = 125 + random_bits() % 5;
    return from_bits(exponent << 23 | (random_bits() & 0x7FFF) << 8);
}

/* The coordinate that gives this pixel in the usual viewport. */
static float at_pixel(uint32_t pixel, float w)
{
    return ((float)pixel + IN_PIXEL - SIDE / 2) / (SIDE / 2) * w;
}

static struct vertex point(uint32_t number, float z)
{
    return (struct vertex){at_pixel(number % SIDE, z), at_pixel(number / SIDE, z), z};
}

/* The depth of each pixel is its number + 1. This finds the sequence of the memory. */
static int record_order(void)
{
    for (uint32_t i = 0; i < MOST_POINTS; i++) {
        vertices[i] = point(i, 1.0f);
        vertices[i].z = (float)(i + 1) / 0x10000;
    }
    list_start(vertices, 1.0f, 0.0f);
    put_projection(11, 0.0f);
    put_projection(15, 1.0f);
    put_viewport(2, 0x10000, 0.0f);
    put_points(MOST_POINTS);
    if (!list_run())
        return 0;
    for (uint32_t i = 0; i < MOST_POINTS; i++)
        results[i] = ge_depths()[i];
    return section_start("ORDER", MOST_POINTS, 1) && section_words(results, MOST_POINTS)
        && section_end();
}

/* The numbers that give one depth. */
struct depth {
    float w, z, scale, center;
};

static void keep_inputs(uint32_t number, struct depth depth)
{
    uint32_t *record = &results[DEPTH_WORDS * number];
    record[0] = to_bits(depth.w);
    record[1] = to_bits(depth.z);
    record[2] = to_bits(depth.scale);
    record[3] = to_bits(depth.center);
}

static int draw_depths(const char *name, uint32_t count)
{
    if (!list_run())
        return 0;
    for (uint32_t i = 0; i < count; i++)
        results[DEPTH_WORDS * i + 4] = ge_depths()[i];
    return section_start(name, count, DEPTH_WORDS)
        && section_words(results, DEPTH_WORDS * count) && section_end();
}

/* Each number of 16 bits from 2^exponent is W. Z is "z" * 2^exponent. */
static int record_reciprocals(const char *name, uint32_t step, int exponent, float z, float scale,
                              float center)
{
    uint32_t count = PARTS / step;
    float power = from_bits((uint32_t)(127 + exponent) << 23);
    for (uint32_t i = 0; i < count; i++) {
        float w = from_bits(to_bits(power) | i * step << 8);
        vertices[i] = point(i, w);
        keep_inputs(i, (struct depth){w, z * power, scale, center});
    }
    list_start(vertices, 0.0f, z * power);
    put_viewport(2, scale, center);
    put_points(count);
    return draw_depths(name, count);
}

/* With a center, the depth is in 0 to 65535 for the two signs of Z. */
static struct depth any_depth(int has_center)
{
    struct depth depth = {any_w(), 0.0f, 0.0f, 0.0f};
    float part = between(0.125f, 1.0f);
    int is_negative = random_bits() & 1;
    depth.z = shorten(is_negative ? -part * depth.w : part * depth.w);
    if (has_center) {
        depth.scale = between(8192.0f, 16384.0f);
        depth.center = between(16384.0f, 32768.0f);
    } else {
        depth.scale = between(32768.0f, 65536.0f);
        if (is_negative)
            depth.scale = -depth.scale;
    }
    return depth;
}

static int record_products(uint32_t count)
{
    list_start(vertices, 0.0f, 0.0f);
    for (uint32_t i = 0; i < count; i++) {
        struct depth depth = any_depth(i % 2);
        vertices[i] = point(i, depth.w);
        put_projection(14, depth.z);
        put_float(Z_SCALE, depth.scale);
        put_float(Z_CENTER, depth.center);
        put_points(1);
        keep_inputs(i, depth);
    }
    return draw_depths("PRODUCT", count);
}

/* Bit n is 1 if the pixel "first" + n is drawn. A line goes along X or Y. */
static uint32_t drawn_pixels(int axis, uint32_t first, uint32_t line, uint32_t count)
{
    volatile uint16_t *colors = ge_colors();
    uint32_t pixels = 0;
    for (uint32_t i = 0; i < count; i++) {
        uint32_t along = first + i;
        uint32_t at = axis == 0 ? line * SIDE + along : along * SIDE + line;
        pixels |= (uint32_t)(colors[at] != 0) << i;
    }
    return pixels;
}

struct positions {
    const char *name;
    int axis;
    float scale, center;
    /* The limits of X / W or Y / W. */
    float low, high;
};

enum { POSITION_WORDS = 5 + STEPS / 2 };

/* One point at 16 screen offsets. Each offset moves it by 1/16 pixel and into the next line. */
static void put_position(const struct positions *set, uint32_t tile)
{
    uint32_t *record = &results[POSITION_WORDS * tile];
    uint32_t along = tile % TILES * TILE, line = tile / TILES * TILE;
    float w = any_w();
    float place = shorten(between(set->low, set->high) * w);
    uint32_t steps = (uint32_t)((place / w * set->scale + set->center) * STEPS);
    for (uint32_t i = 0; i < STEPS; i++) {
        float across = at_pixel(line + i, w);
        struct vertex *vertex = &vertices[tile * STEPS + i];
        vertex->x = set->axis == 0 ? place : across;
        vertex->y = set->axis == 0 ? across : place;
        vertex->z = w;
        put(SCREEN_OFFSET + set->axis, steps - (along + TILE / 2) * STEPS - i);
        put_points(1);
    }
    record[0] = to_bits(place);
    record[1] = to_bits(w);
    record[2] = to_bits(set->scale);
    record[3] = to_bits(set->center);
    record[4] = steps;
}

static void read_position(const struct positions *set, uint32_t tile)
{
    uint32_t *record = &results[POSITION_WORDS * tile];
    uint32_t along = tile % TILES * TILE, line = tile / TILES * TILE;
    for (uint32_t i = 0; i < STEPS; i += 2)
        record[5 + i / 2] = drawn_pixels(set->axis, along, line + i, TILE)
            | drawn_pixels(set->axis, along, line + i + 1, TILE) << 16;
}

static int record_positions(const struct positions *set, uint32_t count)
{
    if (!section_start(set->name, count, POSITION_WORDS))
        return 0;
    while (count > 0) {
        uint32_t tiles = count < TILES * TILES ? count : TILES * TILES;
        list_start(vertices, 0.0f, 0.0f);
        put_viewport(set->axis, set->scale, set->center);
        for (uint32_t tile = 0; tile < tiles; tile++)
            put_position(set, tile);
        if (!list_run())
            return 0;
        for (uint32_t tile = 0; tile < tiles; tile++)
            read_position(set, tile);
        if (!section_words(results, tiles * POSITION_WORDS))
            return 0;
        count -= tiles;
    }
    return section_end();
}

/* A triangle with two corners at the same X, one above the other, and one corner between them. */
struct edge {
    float pair_x, pair_w, single_x, single_w;
    /* Clip Z is slope * W + constant. */
    float slope, constant;
    /* The expected X / W of the vertical side at the right. */
    float place;
};

/* The plane Z = -W is at W = "near", between the pair and the single corner. The GE makes two new
 * corners there with the same X. The pair is at the left. */
static struct edge cut_edge(void)
{
    struct edge edge;
    edge.pair_w = between(1.0f, 2.0f);
    edge.single_w = between(0.25f, 0.75f);
    float near = edge.single_w + (edge.pair_w - edge.single_w) * between(0.2f, 0.8f);
    edge.slope = 1.0f;
    edge.constant = shorten(-2.0f * near);
    near = -0.5f * edge.constant;
    edge.pair_x = shorten(0.25f * edge.pair_w);
    float x = between(0.5f, 0.95f) * near;
    float part = (edge.pair_w - near) / (edge.pair_w - edge.single_w);
    edge.single_x = shorten(edge.pair_x + (x - edge.pair_x) / part);
    x = edge.pair_x + (edge.single_x - edge.pair_x) * part;
    edge.place = x / near;
    return edge;
}

/* The pair has a negative W, and the GE does not clip it, because Z is more than -W. */
static struct edge negative_edge(void)
{
    struct edge edge;
    float w = any_w();
    edge.pair_w = -w;
    edge.pair_x = shorten(-between(0.5f, 0.95f) * w);
    edge.single_w = w;
    edge.single_x = 0.25f * w;
    edge.slope = 0.0f;
    edge.constant = shorten(1.5f * w);
    edge.place = edge.pair_x / edge.pair_w;
    return edge;
}

enum { EDGE_WORDS = 8 + STEPS, EDGES = SIDE / STEPS };

/* The three corners are in one line of pixels, and only its center is in the triangle. */
static void put_edge(const struct edge *edge, uint32_t number)
{
    uint32_t steps = (uint32_t)(edge->place * EDGE_SCALE * STEPS);
    put_projection(10, edge->slope);
    put_projection(14, edge->constant);
    for (uint32_t i = 0; i < STEPS; i++) {
        uint32_t line = number * STEPS + i;
        struct vertex *corner = &vertices[3 * line];
        float center = ((float)line + 0.5f - SIDE / 2) / (SIDE / 2);
        float most = 0.9f / (SIDE / 2);
        corner[0] = (struct vertex){edge->pair_x, (center - most) * edge->pair_w, edge->pair_w};
        corner[1] = (struct vertex){edge->pair_x, (center + most) * edge->pair_w, edge->pair_w};
        corner[2] = (struct vertex){edge->single_x, center * edge->single_w, edge->single_w};
        put(SCREEN_OFFSET, steps - EDGE_COLUMN * STEPS - i);
        put_triangle();
    }
    uint32_t *record = &results[EDGE_WORDS * number];
    record[0] = to_bits(edge->pair_x);
    record[1] = to_bits(edge->pair_w);
    record[2] = to_bits(edge->single_x);
    record[3] = to_bits(edge->single_w);
    record[4] = to_bits(edge->slope);
    record[5] = to_bits(edge->constant);
    record[6] = to_bits(EDGE_SCALE);
    record[7] = steps;
}

static int record_edges(const char *name, struct edge (*make_edge)(void), uint32_t count)
{
    if (!section_start(name, count, EDGE_WORDS))
        return 0;
    for (; count > 0; count -= EDGES) {
        list_start(vertices, 0.0f, 0.0f);
        put(0x1C, 1); /* the clamp of the depth, which also clips */
        put_viewport(0, EDGE_SCALE, 0.0f);
        put_viewport(2, 32767.0f, 32767.0f);
        for (uint32_t i = 0; i < EDGES; i++) {
            struct edge edge = make_edge();
            put_edge(&edge, i);
        }
        if (!list_run())
            return 0;
        for (uint32_t i = 0; i < EDGES * STEPS; i++)
            results[i / STEPS * EDGE_WORDS + 8 + i % STEPS]
                = drawn_pixels(0, EDGE_COLUMN - 16, i, 32);
        if (!section_words(results, EDGES * EDGE_WORDS))
            return 0;
    }
    return section_end();
}

static int record_all_reciprocals(uint32_t step)
{
    return record_reciprocals("W 2^0", step, 0, 1.0f, 65536.0f, 0.0f)
        && record_reciprocals("W 2^1", step, 1, 1.0f, 65536.0f, 0.0f)
        && record_reciprocals("W 2^-1", step, -1, 1.0f, 65536.0f, 0.0f)
        && record_reciprocals("W 2^7", step, 7, 1.0f, 65536.0f, 0.0f)
        && record_reciprocals("W 2^-12", step, -12, 1.0f, 65536.0f, 0.0f)
        && record_reciprocals("HALF", step, 0, 1.0f, 32768.0f, 0.0f)
        && record_reciprocals("NEGATIVE Z", step, 0, -1.0f, -65536.0f, 0.0f)
        && record_reciprocals("CENTER", step, 0, -1.0f, 32768.0f, 32768.0f);
}

static int record_all_positions(uint32_t count)
{
    static const struct positions sets[] = {
        {"X", 0, 4096.0f, 0.0f, 0.5f, 0.98f},
        {"Y", 1, 4096.0f, 0.0f, 0.5f, 0.98f},
        {"X CENTER", 0, 2047.0f, 2048.0f, -0.7f, 0.7f},
        {"Y CENTER", 1, 2047.0f, 2048.0f, -0.7f, 0.7f},
    };
    for (int i = 0; i < 4; i++)
        if (!record_positions(&sets[i], count))
            return 0;
    return 1;
}

int record(enum size size)
{
    uint32_t share = size == SHORT ? SHARE : 1;
    seed = 0;
    return file_start()
        && record_order()
        && record_all_reciprocals(share)
        && record_products(8192 / share)
        && record_all_positions(2048 / share)
        && record_edges("NEW CORNER", cut_edge, 1024 / share)
        && record_edges("NEGATIVE W", negative_edge, 512 / share)
        && file_end();
}
