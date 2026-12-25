#version 450
#extension GL_GOOGLE_include_directive : require
// Calculates one pixel. See docs/design.md#pixel-shader

ivec4 to_integers(vec4 color) {
    return ivec4(round(color * 255.0));
}

// The GE drops the fraction of a color between the vertices. The small part keeps a color without
// a fraction. A pixel at the end of a line can be outside the limits.
ivec4 drop_fractions(vec4 color) {
    return clamp(ivec4(floor(color * 255.0 + 1.0 / 64.0)), 0, 255);
}

#include "rules.glsl"
#include "lines.glsl"
#include "texture.glsl"
#include "pixel_tests.glsl"
#include "blending.glsl"

layout(location = 0) in vec4 in_color;
layout(location = 1) in vec3 in_texture;
// The second color and the fog.
layout(location = 2) in vec4 in_effects;

layout(location = 0) out vec4 out_color;

// A copy of the color buffer from before this group of shapes.
layout(set = 2, binding = 1) uniform sampler2D old_colors;

ivec4 read_old_color() {
    ivec4 old = to_integers(texelFetch(old_colors, ivec2(gl_FragCoord.xy), 0));
    return ivec4(old.rgb, bits.a == 0 ? 0 : old.a);
}

// Drops the low bits that the format does not have, and repeats the high bits.
ivec4 round_to_format(ivec4 color) {
    ivec4 result = color & (ivec4(255) << (8 - bits));
    result |= result >> bits;
    result |= result >> 2 * bits;
    // With 8 bits, the shift would be 32, and GLSL does not define its result.
    result |= result >> min(4 * bits, 31);
    return result & 255;
}

ivec3 add_second_color(ivec3 color, ivec3 second) {
    return min(color + second * second_color_scale, 255);
}

// The level 255 is no fog.
ivec3 add_fog(ivec3 color, int level) {
    return has_fog ? (color * level + fog_color * (255 - level) + 255) / 256 : color;
}

bool is_in_depth_range() {
    // A pixel at the end of a line can be outside the limits.
    int depth = clamp(int(round(gl_FragCoord.z * 65535.0)), 0, 65535);
    return lowest_depth <= depth && depth <= highest_depth;
}

void main() {
    ivec4 color = drop_fractions(in_color);
    Line line = find_line();
    if (has_smooth_lines && line.size != 0) {
        color.a = smooth_alpha(line);
    }
    color = apply_texture(color, in_texture);
    // The texture uses the adjacent pixels, so this must be after it.
    if (!is_in_line(line) || !is_in_depth_range()) {
        discard;
    }
    ivec4 effects = drop_fractions(in_effects);
    color.rgb = add_fog(add_second_color(color.rgb, effects.rgb), effects.a);
    if (!passes_alpha_test(color.a) || !passes_color_test(color.rgb)) {
        discard;
    }
    ivec4 old = read_old_color();
    if (passes_stencil_test(old.a) == draws_stencil_failures) {
        discard;
    }
    color = ivec4(mix_with_old_color(color, old), new_alpha(color.a, old.a));
    color = color & ~kept | old & kept;
    out_color = vec4(round_to_format(color)) / 255.0;
}
