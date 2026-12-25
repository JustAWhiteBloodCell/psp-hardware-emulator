// The data that the compute shaders give to each other. See docs/design.md#transformation

// The number of vertices or triangles for one group. geometry/mod.rs has the same number.
layout(local_size_x = 64) in;

// A vertex or a control point in model coordinates. geometry/model.rs has the same sequence.
struct Point {
    float texture_position[2];
    uint color;
    float normal[3];
    float position[3];
};

// The vertices of one group. They all have the same draw. The function `group_list` in
// geometry/mod.rs has the same sequence.
struct Group {
    uint draw;
    // The number of the first one in its draw.
    uint first;
};

vec3 to_vector(float values[3]) {
    return vec3(values[0], values[1], values[2]);
}

// A vertex in clip coordinates.
struct ClipVertex {
    vec4 position;
    // 0 to 255.
    vec4 color;
    // S, T and Q.
    vec4 texture_position;
    // 0 to 255.
    vec3 second_color;
    // 0 to 255, and 255 is no fog.
    float fog;
};
