// Mixes a texel with the color of a pixel.
// See docs/hardware/graphics-engine.md#texture-filter, #texture-levels and #texture-effects

// All levels, one below the other.
layout(set = 2, binding = 0) uniform sampler2D texels;

struct Level {
    ivec2 size;
    int first_line;
};

// The structure Settings in sampling.rs has the same sequence.
layout(set = 3, binding = 0) uniform Settings {
    int effect;
    bool uses_alpha;
    bool doubles_color;
    int level_mode;
    bvec2 is_clamped;
    // For a smaller and for a larger picture.
    bvec2 is_linear;
    ivec3 environment;
    // In 1/16 of a level.
    int level_bias;
    bool is_textured;
    // S and T are 1 at the end of the texture. In through mode, they are texels, and Q is 1.
    bool has_perspective;
    bool mixes_levels;
    int last_level;
    float level_slope;
    Level levels[8];
};

// The pairs of reciprocal.glsl. Here, a constant table makes each pixel slower.
layout(set = 3, binding = 3) uniform Reciprocals {
    ivec4 reciprocals[64];
};

float reciprocal(float number) {
    int part = reciprocal_part(number);
    ivec4 pairs = reciprocals[part >> 1];
    return reciprocal(number, (part & 1) == 0 ? pairs.xy : pairs.zw);
}

// S / Q and T / Q with 24 bits, and Q. If Q is 0 or less, the GE does not divide.
vec3 divide_by_q(ivec3 coordinates, ivec3 last_bits) {
    float q = to_number(coordinates.z, last_bits.z);
    if (q <= 0.0) {
        return vec3(0.0, 0.0, q);
    }
    float inverse_q = reciprocal(q);
    return vec3(
        product(to_number(coordinates.x, last_bits.x), inverse_q, 24),
        product(to_number(coordinates.y, last_bits.y), inverse_q, 24), shorten(q)
    );
}

const int AUTOMATIC_LEVEL = 0;
const int LEVEL_FROM_SLOPE = 2;

const int DECAL = 1;
const int BLEND = 2;
const int REPLACE = 3;
const int MODULATE = 0;

// In 1/16 texel. The coordinates are S / Q, T / Q and Q. This conversion goes toward 0.
ivec2 to_position(vec3 coordinates, int level) {
    // The sizes are powers of 2, so the calculations are exact.
    vec2 size = vec2(levels[level].size);
    if (!has_perspective) {
        size /= vec2(levels[0].size);
    }
    // The GE does not divide by a Q of 0 or less. The center of a texel has no part of other texels.
    if (coordinates.z <= 0.0) {
        return levels[level].size * 16 - 8;
    }
    return ivec2(coordinates.xy * size * 16.0);
}

ivec4 read_texel(ivec2 position, int level) {
    ivec2 size = levels[level].size;
    ivec2 clamped = clamp(position, ivec2(0), size - 1);
    // The size is a power of 2.
    ivec2 texel = mix(position & (size - 1), clamped, is_clamped);
    return to_integers(texelFetch(texels, texel + ivec2(0, levels[level].first_line), 0));
}

ivec4 read_nearest(ivec2 position, int level) {
    return read_texel(position >> 4, level);
}

// The part of the second color is in 1/16.
ivec4 mix_parts(ivec4 first, ivec4 second, int part) {
    return first * (16 - part) + second * part >> 4;
}

ivec4 read_linear(ivec2 position, int level) {
    ivec2 corner = position - 8;
    ivec2 part = corner & 15;
    ivec2 texel = corner >> 4;
    ivec4 top = mix_parts(read_texel(texel, level), read_texel(texel + ivec2(1, 0), level), part.x);
    ivec4 bottom = mix_parts(
        read_texel(texel + ivec2(0, 1), level), read_texel(texel + ivec2(1, 1), level), part.x
    );
    return mix_parts(top, bottom, part.y);
}

ivec4 read_level(vec3 coordinates, int level, bool linear) {
    ivec2 position = to_position(coordinates, level);
    return linear ? read_linear(position, level) : read_nearest(position, level);
}

// The logarithm in 1/16. The exponent of the number is the integer part.
int logarithm(float number) {
    return (floatBitsToInt(abs(number)) >> 19) - 127 * 16;
}

// The largest change of S or T from one pixel to the next one, in texels. A pixel has 16 steps.
float largest_change(Plane plane, ivec3 last_bits) {
    ivec2 steps = max(abs(plane.along_x), abs(plane.along_y)).xy;
    vec2 change = ldexp(vec2(steps), last_bits.xy + 4 - FRACTION_BITS);
    change *= has_perspective ? vec2(levels[0].size) : vec2(1.0);
    return max(change.x, change.y);
}

// The level in 1/16. It is more than 0 when the texture is larger than its picture.
int find_level(float largest_change, float q) {
    int change = logarithm(largest_change);
    int distance = logarithm(q);
    switch (level_mode) {
        case AUTOMATIC_LEVEL:
            return change - distance + level_bias;
        case LEVEL_FROM_SLOPE:
            return logarithm(level_slope) - distance + 16 + level_bias;
        default:
            return level_bias;
    }
}

// Only a perspective and these two modes need Q.
float level_q(Plane plane, int last_bit) {
    bool needs_q = level_mode == AUTOMATIC_LEVEL || level_mode == LEVEL_FROM_SLOPE;
    if (!has_perspective || !needs_q) {
        return 1.0;
    }
    return shorten(to_number(value_at(plane, level_pixel()).z, last_bit));
}

ivec4 read_texture(Plane plane, ivec3 last_bits) {
    vec3 coordinates = divide_by_q(value_at(plane, pixel_center()).xyz, last_bits);
    int level = find_level(largest_change(plane, last_bits), level_q(plane, last_bits.z));
    bool linear = level > 0 ? is_linear.x : is_linear.y;
    level = clamp(level, 0, last_level * 16);
    if (!mixes_levels) {
        return read_level(coordinates, level + 8 >> 4, linear);
    }
    int part = level & 15;
    ivec4 color = read_level(coordinates, level >> 4, linear);
    if (part == 0) {
        return color;
    }
    ivec4 next = read_level(coordinates, (level >> 4) + 1, linear);
    return mix_parts(color, next, part);
}

ivec3 mix_colors(ivec3 color, ivec4 texel) {
    int scale = doubles_color ? 2 : 1;
    switch (effect) {
        case MODULATE:
            return (color + 1) * texel.rgb * scale / 256;
        case DECAL:
            if (!uses_alpha) {
                return texel.rgb * scale;
            }
            return ((color + 1) * (255 - texel.a) + (texel.rgb + 1) * texel.a) * scale / 256;
        case BLEND:
            return ((255 - texel.rgb) * color + texel.rgb * environment + 255) * scale / 256;
        case REPLACE:
            return texel.rgb * scale;
        default:
            return (color + texel.rgb) * scale;
    }
}

int mix_alpha(int alpha, int texel) {
    if (!uses_alpha || effect == DECAL) {
        return alpha;
    }
    return effect == REPLACE ? texel : (alpha + 1) * texel / 256;
}

ivec4 apply_texture(ivec4 color, Plane coordinates, ivec3 last_bits) {
    if (!is_textured) {
        return color;
    }
    ivec4 texel = read_texture(coordinates, last_bits);
    ivec4 mixed = ivec4(mix_colors(color.rgb, texel), mix_alpha(color.a, texel.a));
    return clamp(mixed, 0, 255);
}
