#version 450
// Puts a vertex in screen coordinates on the screen. See docs/design.md#renderer
// W is 1, so all values change in a linear way on the screen.

// The viewport has 1024 x 1024 pixels, which is the range of the screen coordinates.
const float HALF_VIEWPORT = 512.0;
// The depth buffer rounds to the nearest of its 65536 numbers, and the GE drops the fraction. The
// small part keeps a number without a fraction.
const float DEPTH_SHIFT = 0.5 - 1.0 / 64.0;
const float LAST_DEPTH = 65535.0;

// The depth is 0 to 65535.
layout(location = 0) in vec3 in_position;
layout(location = 1) in vec4 in_color;
layout(location = 2) in vec3 in_texture;
// The second color and the fog.
layout(location = 3) in vec4 in_effects;
// The two ends of a line. See lines.glsl
layout(location = 4) in vec4 in_line;

layout(location = 0) out vec4 out_color;
layout(location = 1) out vec3 out_texture;
layout(location = 2) out vec4 out_effects;
layout(location = 3) flat out vec4 out_line;

// The Y axis of SDL points up, and the Y axis of the PSP points down.
vec2 to_clip_space(vec2 pixels) {
    return vec2(pixels.x / HALF_VIEWPORT - 1.0, 1.0 - pixels.y / HALF_VIEWPORT);
}

void main() {
    float depth = (in_position.z - DEPTH_SHIFT) / LAST_DEPTH;
    gl_Position = vec4(to_clip_space(in_position.xy), depth, 1.0);
    out_color = in_color;
    out_texture = in_texture;
    out_effects = in_effects;
    out_line = in_line;
}
