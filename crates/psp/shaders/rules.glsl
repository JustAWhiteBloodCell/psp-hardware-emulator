// The rules of a draw for each pixel.

// The structure Rules in rules.rs has the same sequence.
layout(set = 3, binding = 1) uniform Rules {
    // The bits of each color in the format of the buffer.
    ivec4 bits;
    // The bits of the old color that stay.
    ivec4 kept;
    // The comparison, the reference and the mask.
    ivec3 alpha_test;
    ivec3 color_test;
    ivec3 stencil_test;
    bool draws_stencil_failures;
    ivec3 fixed_source;
    int source_factor;
    ivec3 fixed_destination;
    int destination_factor;
    ivec3 fog_color;
    bool has_fog;
    int blend_operation;
    int logic_operation;
    int stencil_operation;
    int lowest_depth;
    int highest_depth;
    // The second color is multiplied with this number. 0 is no second color.
    int second_color_scale;
    bool has_smooth_lines;
    // The first index is Y. Without dithering, each value is 0.
    ivec4 dither[4];
};
