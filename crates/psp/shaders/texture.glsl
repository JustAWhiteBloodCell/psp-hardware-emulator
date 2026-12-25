// Mixes a texel with the color of a pixel.
// See docs/hardware/graphics-engine.md#texture-filter and #texture-effects

layout(set = 2, binding = 0) uniform sampler2D texels;

// The structure Settings in sampling.rs has the same sequence.
layout(set = 3, binding = 0) uniform Settings {
    int effect;
    bool uses_alpha;
    bool doubles_color;
    bool is_level_automatic;
    bvec2 is_clamped;
    // For a smaller and for a larger picture.
    bvec2 is_linear;
    ivec3 environment;
    // In 1/16 of a level.
    int level_bias;
    bool is_textured;
    // The coordinates are S / W, T / W and Q / W. In through mode, they are texels.
    bool has_perspective;
};

const int DECAL = 1;
const int BLEND = 2;
const int REPLACE = 3;
const int MODULATE = 0;

vec2 to_texels(vec3 coordinates) {
    if (!has_perspective) {
        return coordinates.xy;
    }
    vec2 size = vec2(textureSize(texels, 0));
    // The GE does not divide by a Q of 0 or less. The center of a texel has no part of other texels.
    if (coordinates.z <= 0.0) {
        return size - 0.5;
    }
    return coordinates.xy / coordinates.z * size;
}

// The size is a power of 2.
ivec2 to_texel(ivec2 position) {
    ivec2 size = textureSize(texels, 0);
    ivec2 clamped = clamp(position, ivec2(0), size - 1);
    return mix(position & (size - 1), clamped, is_clamped);
}

ivec4 read_texel(ivec2 position) {
    return to_integers(texelFetch(texels, to_texel(position), 0));
}

ivec4 read_nearest(ivec2 position) {
    return read_texel(position >> 8);
}

// Uses 4 bits for the location between the centers of the texels.
ivec4 read_linear(ivec2 position) {
    ivec2 corner = position - 128;
    ivec2 part = corner >> 4 & 15;
    ivec2 texel = corner >> 8;
    ivec4 top = read_texel(texel) * (16 - part.x) + read_texel(texel + ivec2(1, 0)) * part.x;
    ivec4 bottom = read_texel(texel + ivec2(0, 1)) * (16 - part.x)
        + read_texel(texel + ivec2(1, 1)) * part.x;
    return top * (16 - part.y) + bottom * part.y >> 8;
}

// The logarithm in 1/16. The exponent of the number is the integer part.
int logarithm(float number) {
    return (floatBitsToInt(number) >> 19) - 127 * 16;
}

// The level is more than 0 when the texture is larger than its picture.
bool is_picture_smaller(vec2 coordinates) {
    float texels_for_pixel = max(abs(dFdx(coordinates.x)), abs(dFdy(coordinates.y)));
    int level = is_level_automatic ? logarithm(texels_for_pixel) : 0;
    return level + level_bias > 0;
}

ivec4 read_texture(vec2 coordinates) {
    // The coordinates have 8 bits after the point.
    ivec2 position = ivec2(coordinates * 256.0);
    bool linear = is_picture_smaller(coordinates) ? is_linear.x : is_linear.y;
    return linear ? read_linear(position) : read_nearest(position);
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

ivec4 apply_texture(ivec4 color, vec2 coordinates) {
    ivec4 texel = read_texture(coordinates);
    ivec4 mixed = ivec4(mix_colors(color.rgb, texel), mix_alpha(color.a, texel.a));
    return is_textured ? clamp(mixed, 0, 255) : color;
}
