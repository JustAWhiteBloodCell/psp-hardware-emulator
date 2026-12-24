// The data that the compute shaders give to each other. See docs/design.md#transformation

// The number of vertices or triangles for one group. geometry/mod.rs has the same number.
layout(local_size_x = 64) in;

// A vertex or a control point in model coordinates. geometry/model.rs has the same sequence.
struct Point {
    vec2 texture_position;
    uint color;
    float position[3];
};

// A vertex in clip coordinates.
struct ClipVertex {
    vec4 position;
    // 0 to 255.
    vec4 color;
    // S, T and Q.
    vec4 texture_position;
};
