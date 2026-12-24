// The tests for one pixel, and its new stencil value.
// See docs/hardware/graphics-engine.md#pixel-tests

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
    int stencil_operation;
};

bool compare(int comparison, int left, int right) {
    switch (comparison) {
        case 0: return false;
        case 1: return true;
        case 2: return left == right;
        case 3: return left != right;
        case 4: return left < right;
        case 5: return left <= right;
        case 6: return left > right;
        default: return left >= right;
    }
}

bool passes_alpha_test(int alpha) {
    int mask = alpha_test.z;
    return compare(alpha_test.x, alpha & mask, alpha_test.y & mask);
}

bool passes_color_test(ivec3 color) {
    int mask = color_test.z;
    int number = color.r | color.g << 8 | color.b << 16;
    return compare(color_test.x, number & mask, color_test.y & mask);
}

bool passes_stencil_test(int old) {
    int mask = stencil_test.z;
    return compare(stencil_test.x, stencil_test.y & mask, old & mask);
}

// The stencil value is the old alpha. The last operation is not a number of the GE.
int new_alpha(int alpha, int old) {
    int step = 1 << (8 - bits.a);
    switch (stencil_operation) {
        case 1: return 0;
        case 2: return stencil_test.y;
        case 3: return 255 - old;
        case 4: return min(old + step, 255);
        case 5: return max(old - step, 0);
        case 8: return alpha;
        default: return old;
    }
}
