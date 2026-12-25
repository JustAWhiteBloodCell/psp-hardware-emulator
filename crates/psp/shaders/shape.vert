#version 450
#extension GL_GOOGLE_include_directive : require
// Puts a vertex in screen coordinates on the screen. See docs/design.md#renderer
// W is 1, so all values change in a linear way on the screen.

#include "numbers.glsl"
#include "coordinates.glsl"
#include "ends.glsl"
#include "plane.glsl"

// The viewport has 1024 x 1024 pixels, which is the range of the screen coordinates.
const float HALF_VIEWPORT = 512.0;
// The number of values of a vertex. renderer/shapes.rs and clip.comp write them.
const uint VERTEX_SIZE = 19;
// The first of these values. The depth is a whole number.
const uint DEPTH = 2;
const uint COLOR = 3;
const uint TEXTURE = 7;
// The second color and the fog.
const uint EFFECTS = 10;
// The two ends of a line or a rectangle, and what they are. See ends.glsl
const uint ENDS = 14;
const uint ENDS_KIND = 18;
// In pixels. A place outside this limit moves to it.
const float FARTHEST = 65536.0;

// Three vertices for each triangle.
layout(std430, set = 0, binding = 0) readonly buffer Vertices {
    float vertices[];
};

// The exponents of the last bits of S, T and Q. See coordinates.glsl
layout(location = 0) flat out ivec3 out_last_bits;
// The two ends of a line. They are equal if the shape is not a line.
layout(location = 1) flat out vec4 out_line;
// The planes of the color and of the effects.
layout(location = 2) flat out ivec4 out_color[3];
layout(location = 5) flat out ivec4 out_effects[3];
// The plane of S, T, Q and the depth.
layout(location = 8) flat out ivec4 out_coordinates[3];
// The corners of a triangle, clockwise on the screen, and its direction. See spans.glsl
layout(location = 11) flat out ivec2 out_corners[3];
layout(location = 14) flat out int out_direction;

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

struct Shape {
    ivec2 places[3];
    ivec2 ends[2];
    float ends_kind;
};

Shape read_shape(uint first) {
    Shape shape;
    for (uint i = 0; i < 3; i++) {
        shape.places[i] = to_steps(read_pair(first + i, 0));
    }
    vec4 ends = read_four(first, ENDS);
    shape.ends = ivec2[](to_steps(ends.xy), to_steps(ends.zw));
    shape.ends_kind = read_pair(first, ENDS_KIND - 1).y;
    return shape;
}

// The two triangles of a line start with a corner at its start, and they end with one at its end.
Plane find_plane(Shape shape, ivec4 values[3]) {
    if (shape.ends_kind == LINE_ENDS) {
        return line_plane(shape.ends[0], shape.ends[1], values[0], values[2]);
    }
    return triangle_plane(shape.places, values);
}

Plane color_plane(uint first, uint part, Shape shape) {
    ivec4 values[3];
    for (uint i = 0; i < 3; i++) {
        values[i] = ivec4(round(read_four(first + i, part) * 255.0));
    }
    return find_plane(shape, values);
}

// The three corners that give the texture coordinates of a rectangle. S and Q change with X, and T
// changes with Y. If the texture is turned, S changes with Y, and T changes with X. The depth is that of
// the second vertex.
void find_rectangle(inout Shape shape, inout ivec4 values[3]) {
    ivec2 start = shape.ends[0];
    ivec2 end = shape.ends[1];
    bool goes_up = start.x < end.x && start.y > end.y;
    bool is_turned = (start.x < end.x) != (start.y < end.y);
    ivec2 smallest = min(start, end);
    ivec2 largest = max(start, end);
    shape.places = goes_up ? ivec2[](start, end, largest)
                           : ivec2[](smallest, ivec2(largest.x, smallest.y), ivec2(smallest.x, largest.y));
    ivec4 of_ends[2] = ivec4[](values[0], values[2]);
    for (int i = 0; i < 3; i++) {
        int column = shape.places[i].x == start.x ? 0 : 1;
        int row = shape.places[i].y == start.y ? 0 : 1;
        values[i] = ivec4(
            of_ends[is_turned ? row : column].x, of_ends[is_turned ? column : row].y,
            of_ends[column].z, of_ends[1].w
        );
    }
}

Plane coordinate_plane(uint first, Shape shape, out ivec3 bits) {
    vec3 corners[3];
    for (uint i = 0; i < 3; i++) {
        corners[i] = read_four(first + i, TEXTURE).xyz;
    }
    bits = last_bits(corners);
    ivec4 values[3] = to_fixed(corners, bits);
    for (uint i = 0; i < 3; i++) {
        values[i].w = int(read_pair(first + i, DEPTH).x);
    }
    if (shape.ends_kind == RECTANGLE_ENDS) {
        find_rectangle(shape, values);
    }
    return find_plane(shape, values);
}

ivec2[3] clockwise(ivec2 places[3]) {
    bool is_turned = cross_product(places[1] - places[0], places[2] - places[0]).high < 0;
    return is_turned ? ivec2[](places[0], places[2], places[1]) : places;
}

int direction(Shape shape) {
    if (shape.ends_kind != NO_ENDS) {
        return NO_DIRECTION;
    }
    return starts_on_the_right(shape.places) ? TO_THE_LEFT : TO_THE_RIGHT;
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
    Shape shape = read_shape(first);
    // The pixel shader gives the depth.
    gl_Position = vec4(to_clip_space(read_pair(vertex, 0)), 0.0, 1.0);
    out_line = shape.ends_kind == LINE_ENDS ? read_four(vertex, ENDS) : vec4(0.0);
    out_color = to_output(color_plane(first, COLOR, shape));
    out_effects = to_output(color_plane(first, EFFECTS, shape));
    out_corners = clockwise(shape.places);
    out_direction = direction(shape);
    out_coordinates = to_output(coordinate_plane(first, shape, out_last_bits));
}
