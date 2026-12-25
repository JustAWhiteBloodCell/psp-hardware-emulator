// The pixel that gives Q for the level of a texture. Four pixels of a line in a triangle use the same
// one. See docs/hardware/graphics-engine.md#texture-levels

// The corners of the triangle, clockwise on the screen.
layout(location = 11) flat in ivec2 in_corners[3];
// One of the directions in ends.glsl.
layout(location = 14) flat in int in_direction;

// The center of a pixel. A center on the left or the top side is in the triangle.
bool is_in_triangle(ivec2 center) {
    for (int i = 0; i < 3; i++) {
        ivec2 side = in_corners[(i + 1) % 3] - in_corners[i];
        Long distance = cross_product(side, center - in_corners[i]);
        bool is_on_side = distance.high == 0 && distance.low == 0;
        bool is_left_or_top = side.y < 0 || side.y == 0 && side.x > 0;
        if (distance.high < 0 || is_on_side && !is_left_or_top) {
            return false;
        }
    }
    return true;
}

// The second pixel in the direction of the GE, or the first one that is in the triangle.
ivec2 level_pixel() {
    ivec2 center = pixel_center();
    if (in_direction == NO_DIRECTION) {
        return center;
    }
    int first = (screen_pixel().x & ~3) * PIXEL + HALF_PIXEL;
    const int ORDER[4] = int[](1, 0, 2, 3);
    for (int i = 0; i < 4; i++) {
        int at = in_direction == TO_THE_RIGHT ? ORDER[i] : 3 - ORDER[i];
        ivec2 candidate = ivec2(first + at * PIXEL, center.y);
        if (is_in_triangle(candidate)) {
            return candidate;
        }
    }
    return center;
}
