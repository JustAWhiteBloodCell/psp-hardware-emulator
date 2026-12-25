#version 450
#extension GL_GOOGLE_include_directive : require
// Calculates one pixel. See docs/design.md#pixel-shader

ivec4 to_integers(vec4 color) {
    return ivec4(round(color * 255.0));
}

#include "numbers.glsl"
#include "coordinates.glsl"
#include "rules.glsl"
#include "place.glsl"
#include "plane.glsl"
#include "lines.glsl"
#include "ends.glsl"
#include "spans.glsl"
#include "texture.glsl"
#include "pixel_tests.glsl"
#include "blending.glsl"

// The exponents of the last bits of S, T and Q.
layout(location = 0) flat in ivec3 in_last_bits;
// The three parts of a plane.
layout(location = 2) flat in ivec4 in_color[3];
// The second color and the fog.
layout(location = 5) flat in ivec4 in_effects[3];
// S, T, Q and the depth.
layout(location = 8) flat in ivec4 in_coordinates[3];

layout(location = 0) out vec4 out_color;

const int LAST_DEPTH = 65535;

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

Plane to_plane(ivec4 parts[3]) {
    return Plane(parts[0], parts[1], parts[2]);
}

// A pixel at the end of a line can be outside the limits.
ivec4 smooth_color(ivec4 parts[3]) {
    return clamp(value_at(to_plane(parts), pixel_center()), 0, 255);
}

bool is_in_depth_range(int depth) {
    return lowest_depth <= depth && depth <= highest_depth;
}

void main() {
    Line line = find_line();
    Plane coordinates = to_plane(in_coordinates);
    // A pixel at the end of a line can be outside the limits.
    int depth = clamp(value_at(coordinates, pixel_center()).w, 0, LAST_DEPTH);
    if (!is_in_line(line) || !is_in_depth_range(depth)) {
        discard;
    }
    gl_FragDepth = float(depth) / float(LAST_DEPTH);
    ivec4 color = smooth_color(in_color);
    if (has_smooth_lines && line.size != 0) {
        color.a = smooth_alpha(line);
    }
    color = apply_texture(color, coordinates, in_last_bits);
    ivec4 effects = smooth_color(in_effects);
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
