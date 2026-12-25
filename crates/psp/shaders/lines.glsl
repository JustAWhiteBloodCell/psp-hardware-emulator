// Finds if a line has this pixel. See docs/hardware/graphics-engine.md#lines

// The start and the end of the line in pixels. The two are equal if the shape is not a line.
layout(location = 1) flat in vec4 in_line;

// Numbers of 1/16 pixel.
const int PIXEL = 16;
const int HALF_PIXEL = 8;

ivec2 pixel_center() {
    return screen_pixel() * PIXEL + HALF_PIXEL;
}

// The offset is from the center of the pixel. X is along the longer axis of the line.
bool is_in_diamond(ivec2 offset) {
    int distance = abs(offset.x) + abs(offset.y);
    return distance < HALF_PIXEL || distance == HALF_PIXEL && offset.y < 0;
}

// The coordinates are for the center of the pixel. X is along the longer axis of the line.
struct Line {
    ivec2 start;
    ivec2 end;
    // From the start to the center of the pixel, along the longer axis.
    int steps;
    int size;
};

// The size is 0 if the shape is not a line.
Line find_line() {
    ivec4 ends = ivec4(floor(in_line * PIXEL)) - pixel_center().xyxy;
    ivec2 size = ends.zw - ends.xy;
    if (abs(size.x) <= abs(size.y)) {
        ends = ends.yxwz;
        size = size.yx;
    }
    return Line(ends.xy, ends.zw, -ends.x * sign(size.x), abs(size.x));
}

// The location of the line in this column of pixels, from the center of the pixel. The result is
// multiplied with the size. The triangles of the line contain only pixels near it. Thus the result
// is small, and the lost high bits of the products have no effect.
int find_location(Line line) {
    return line.start.y * line.size + (line.end.y - line.start.y) * line.steps;
}

bool is_in_line(Line line) {
    if (line.size == 0) {
        return true;
    }
    if (is_in_diamond(line.end)) {
        return false;
    }
    if (line.steps < 0) {
        return is_in_diamond(line.start);
    }
    int location = find_location(line);
    int half_pixel = HALF_PIXEL * line.size;
    return line.steps < line.size && -half_pixel <= location && location < half_pixel;
}

// The alpha is 128 for a distance of 0. The distance is a multiple of 1/256 pixel. Its change along the
// line has the steps of a smooth color.
int smooth_alpha(Line line) {
    int change = divide((line.start.y - line.end.y) * PIXEL, divisor(uint(line.size)));
    int distance = (-line.start.y * PIXEL << FRACTION_BITS) + change * line.steps >> FRACTION_BITS;
    return 128 - abs(distance);
}
