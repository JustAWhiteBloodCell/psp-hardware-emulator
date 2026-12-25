#version 450
#extension GL_GOOGLE_include_directive : require
// Puts a vertex in screen coordinates on the screen. See docs/design.md#renderer
// W is 1, so all values change in a linear way on the screen.

#include "plane.glsl"

// The viewport has 1024 x 1024 pixels, which is the range of the screen coordinates.
const float HALF_VIEWPORT = 512.0;
// The depth buffer rounds to the nearest of its 65536 numbers, and the GE drops the fraction. The
// small part keeps a number without a fraction.
const float DEPTH_SHIFT = 0.5 - 1.0 / 64.0;
const float LAST_DEPTH = 65535.0;
// The number of values of a vertex. renderer/shapes.rs and clip.comp write them.
const uint VERTEX_SIZE = 18;
// The first of these values.
const uint COLOR = 3;
const uint TEXTURE = 7;
// The second color and the fog.
const uint EFFECTS = 10;
// The two ends of a line. See lines.glsl
const uint LINE = 14;
// In pixels. A place outside this limit moves to it.
const float FARTHEST = 65536.0;

// Three vertices for each triangle.
layout(std430, set = 0, binding = 0) readonly buffer Vertices {
    float vertices[];
};

layout(location = 0) out vec3 out_texture;
layout(location = 1) flat out vec4 out_line;
// The planes of the color and of the effects.
layout(location = 2) flat out ivec4 out_color[3];
layout(location = 5) flat out ivec4 out_effects[3];

vec2 read_pair(uint vertex, uint part) {
    uint at = vertex * VERTEX_SIZE + part;
    return vec2(vertices[at], vertices[at + 1]);
}

vec4 read_four(uint vertex, uint part) {
    return vec4(read_pair(vertex, part), read_pair(vertex, part + 2));
}

// In 1/16 pixel, toward 0.
ivec2 to_steps(vec2 pixels) {
    return ivec2(clamp(pixels, -FARTHEST, FARTHEST) * 16.0);
}

// The two triangles of a line start with a corner at its start, and they end with one at its end.
Plane find_plane(uint first, uint part, vec4 line) {
    ivec2 places[3];
    ivec4 values[3];
    for (uint i = 0; i < 3; i++) {
        places[i] = to_steps(read_pair(first + i, 0));
        values[i] = ivec4(round(read_four(first + i, part) * 255.0));
    }
    if (line.xy != line.zw) {
        return line_plane(to_steps(line.xy), to_steps(line.zw), values[0], values[2]);
    }
    return triangle_plane(places, values);
}

ivec4[3] to_output(Plane plane) {
    return ivec4[](plane.start, plane.along_x, plane.along_y);
}

// The Y axis of SDL points up, and the Y axis of the PSP points down.
vec2 to_clip_space(vec2 pixels) {
    return vec2(pixels.x / HALF_VIEWPORT - 1.0, 1.0 - pixels.y / HALF_VIEWPORT);
}

void main() {
    uint vertex = uint(gl_VertexIndex);
    uint first = vertex - vertex % 3;
    // The depth is 0 to 65535.
    vec3 position = read_four(vertex, 0).xyz;
    vec4 line = read_four(vertex, LINE);
    float depth = (position.z - DEPTH_SHIFT) / LAST_DEPTH;
    gl_Position = vec4(to_clip_space(position.xy), depth, 1.0);
    out_texture = read_four(vertex, TEXTURE).xyz;
    out_line = line;
    out_color = to_output(find_plane(first, COLOR, line));
    out_effects = to_output(find_plane(first, EFFECTS, line));
}
