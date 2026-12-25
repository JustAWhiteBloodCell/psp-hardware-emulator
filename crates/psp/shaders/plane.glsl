// Calculates the values of a pixel between the corners of a shape with integers, as the GE does.
// See docs/hardware/graphics-engine.md#smooth-colors
//
// A sum can lose its high bits. The value of a pixel in the shape is small, so its bits stay correct.

const int FRACTION_BITS = 14;
const int RECIPROCAL_BITS = 16;
// The products of larger distances have more than 32 bits.
const int LARGEST_SIZE = 0xFFFF;

// Four values at the place (0, 0), and their changes for 1/16 pixel along X and Y. All of them have
// FRACTION_BITS.
struct Plane {
    ivec4 start;
    ivec4 along_x;
    ivec4 along_y;
};

ivec4 value_at(Plane plane, ivec2 place) {
    return plane.start + plane.along_x * place.x + plane.along_y * place.y >> FRACTION_BITS;
}

Plane plane_through(ivec4 value, ivec2 place, ivec4 along_x, ivec4 along_y) {
    ivec4 start = (value << FRACTION_BITS) - along_x * place.x - along_y * place.y;
    return Plane(start, along_x, along_y);
}

// 1 / size is reciprocal / 2^shift, without the other bits.
struct Divisor {
    uint reciprocal;
    int shift;
};

Divisor divisor(uint size) {
    int exponent = findMSB(size);
    uint rest = 1u << exponent;
    uint reciprocal = 0;
    // The first step gives the bit before the point.
    for (int i = 0; i <= RECIPROCAL_BITS; i++) {
        bool is_long = false;
        if (i > 0) {
            is_long = rest >> 31 != 0;
            rest <<= 1;
        }
        bool is_larger = is_long || rest >= size;
        rest -= is_larger ? size : 0;
        reciprocal = reciprocal << 1 | uint(is_larger);
    }
    return Divisor(reciprocal, exponent + RECIPROCAL_BITS);
}

// A number with 64 bits and a sign.
struct Long {
    int high;
    uint low;
};

Long subtract(Long first, Long second) {
    uint borrow;
    uint low = usubBorrow(first.low, second.low, borrow);
    return Long(first.high - second.high - int(borrow), low);
}

// first.x * second.y - first.y * second.x
Long cross_product(ivec2 first, ivec2 second) {
    Long products[2];
    imulExtended(first.x, second.y, products[0].high, products[0].low);
    imulExtended(first.y, second.x, products[1].high, products[1].low);
    return subtract(products[0], products[1]);
}

// The change for 1/16 pixel. It goes to the next smaller number, also below 0. The change is from a
// triangle with sides of 16 bits and values of 15 bits and a sign, so its size has 32 bits or less.
int divide(Long change, Divisor divisor) {
    if (change.high == 0 && change.low == 0) {
        return 0;
    }
    bool is_negative = change.high < 0;
    uint size = is_negative ? 0u - change.low : change.low;
    uint high, low;
    umulExtended(size, divisor.reciprocal, high, low);
    if (is_negative) {
        high -= uint(low == 0);
        low--;
    }
    int shift = divisor.shift - FRACTION_BITS;
    int result = int(shift < 32 ? low >> shift | high << (32 - shift) : high >> (shift - 32));
    return is_negative ? ~result : result;
}

int divide(int change, Divisor divisor) {
    return divide(Long(change >> 31, uint(change)), divisor);
}

ivec4 divide(ivec4 changes, Divisor divisor) {
    ivec4 result;
    for (int i = 0; i < 4; i++) {
        result[i] = divide(changes[i], divisor);
    }
    return result;
}

// Each row is a value, with its changes along two sides and the parts of these sides on one axis.
ivec4 divide(ivec4 first, ivec4 second, ivec2 sides, Divisor divisor) {
    ivec4 result;
    for (int i = 0; i < 4; i++) {
        result[i] = divide(cross_product(ivec2(first[i], second[i]), sides), divisor);
    }
    return result;
}

bool is_above(ivec2 first, ivec2 second) {
    return first.y < second.y || first.y == second.y && first.x < second.x;
}

// If the longest side along Y is on the right, the GE goes from right to left.
bool starts_on_the_right(ivec2 places[3]) {
    int top = 0;
    int bottom = 0;
    for (int i = 1; i < 3; i++) {
        top = is_above(places[i], places[top]) ? i : top;
        bottom = is_above(places[bottom], places[i]) ? i : bottom;
    }
    int middle = 3 - top - bottom;
    bool has_flat_side = places[top].y == places[middle].y || places[middle].y == places[bottom].y;
    Long side = cross_product(places[bottom] - places[top], places[middle] - places[top]);
    return !has_flat_side && side.high >= 0;
}

// The corner on the left or on the right gives the start of the values.
int start_corner(ivec2 places[3]) {
    int left = 0;
    int right = 0;
    for (int i = 1; i < 3; i++) {
        ivec2 place = places[i];
        left = is_above(place.yx, places[left].yx) ? i : left;
        right = is_above(ivec2(place.y, -place.x), ivec2(places[right].y, -places[right].x)) ? i : right;
    }
    return starts_on_the_right(places) ? right : left;
}

// For a triangle that is too large for the integers. This is not the calculation of the GE.
Plane large_plane(ivec2 places[3], ivec4 values[3]) {
    vec2 first = vec2(places[1] - places[0]);
    vec2 second = vec2(places[2] - places[0]);
    float area = first.x * second.y - first.y * second.x;
    vec4 first_change = vec4(values[1] - values[0]);
    vec4 second_change = vec4(values[2] - values[0]);
    float scale = area == 0.0 ? 0.0 : float(1 << FRACTION_BITS) / area;
    return plane_through(
        values[0], places[0],
        ivec4(floor((first_change * second.y - second_change * first.y) * scale)),
        ivec4(floor((second_change * first.x - first_change * second.x) * scale))
    );
}

Plane triangle_plane(ivec2 places[3], ivec4 values[3]) {
    ivec4 no_change = ivec4(0);
    if (values[0] == values[1] && values[1] == values[2]) {
        return plane_through(values[0], places[0], no_change, no_change);
    }
    ivec2 smallest = min(places[0], min(places[1], places[2]));
    ivec2 largest = max(places[0], max(places[1], places[2]));
    if (any(greaterThan(largest - smallest, ivec2(LARGEST_SIZE)))) {
        return large_plane(places, values);
    }
    ivec2 first = places[1] - places[0];
    ivec2 second = places[2] - places[0];
    Long area = cross_product(first, second);
    if (area.high == 0 && area.low == 0) {
        return plane_through(values[0], places[0], no_change, no_change);
    }
    int direction = area.high < 0 ? -1 : 1;
    ivec4 first_change = (values[1] - values[0]) * direction;
    ivec4 second_change = (values[2] - values[0]) * direction;
    // The size of the area has 32 bits.
    Divisor divisor = divisor(area.high < 0 ? 0u - area.low : area.low);
    int start = start_corner(places);
    return plane_through(
        values[start], places[start],
        divide(first_change, second_change, ivec2(first.y, second.y), divisor),
        divide(second_change, first_change, ivec2(second.x, first.x), divisor)
    );
}

// The values change along the longer axis.
Plane line_plane(ivec2 start, ivec2 end, ivec4 first, ivec4 last) {
    ivec2 size = end - start;
    int axis = abs(size.x) > abs(size.y) ? 0 : 1;
    ivec4 along[2] = ivec4[](ivec4(0), ivec4(0));
    along[axis] = divide(last - first, divisor(abs(size[axis]))) * sign(size[axis]);
    return plane_through(first, start, along[0], along[1]);
}
