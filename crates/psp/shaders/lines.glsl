// Finds if a line has this pixel. See docs/hardware/graphics-engine.md#lines

// The start and the end of the line in pixels. The two are equal if the shape is not a line.
layout(location = 3) flat in vec4 in_line;

// Numbers of 1/16 pixel.
const int PIXEL = 16;
const int HALF_PIXEL = 8;

// The offset is from the center of the pixel. X is along the longer axis of the line.
bool is_in_diamond(ivec2 offset) {
    int distance = abs(offset.x) + abs(offset.y);
    return distance < HALF_PIXEL || distance == HALF_PIXEL && offset.y < 0;
}

// The triangles of the line contain only pixels near it. Thus the results of the two products are
// small, and the lost high bits of the products have no effect.
bool is_in_line() {
    ivec4 line = ivec4(floor(in_line * PIXEL));
    ivec2 start = line.xy;
    ivec2 end = line.zw;
    ivec2 center = ivec2(gl_FragCoord.xy) * PIXEL + HALF_PIXEL;
    ivec2 size = end - start;
    if (size == ivec2(0)) {
        return true;
    }
    if (abs(size.x) <= abs(size.y)) {
        start = start.yx;
        end = end.yx;
        center = center.yx;
        size = size.yx;
    }
    if (is_in_diamond(end - center)) {
        return false;
    }
    int steps = (center.x - start.x) * sign(size.x);
    int length = abs(size.x);
    if (steps < 0) {
        return is_in_diamond(start - center);
    }
    // The location of the line in this column of pixels, multiplied with the length.
    int location = (start.y - center.y + HALF_PIXEL) * length + size.y * steps;
    return steps < length && 0 <= location && location < PIXEL * length;
}
