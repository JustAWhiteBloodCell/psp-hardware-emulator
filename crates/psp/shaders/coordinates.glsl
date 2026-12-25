// S, T and Q of a texture between the corners of a shape. The GE calculates them with integers.
// See docs/hardware/graphics-engine.md#texture-coordinates-of-a-pixel
//
// The three numbers of one coordinate have the same last bit. The largest one has 15 bits.

// The exponent of the last bit.
int last_bit(float first, float second, float third) {
    int largest = max(exponent_bits(first), max(exponent_bits(second), exponent_bits(third)));
    return largest - 127 - 14;
}

// Drops the bits below the last bit.
int to_fixed(float number, int last_bit) {
    int exponent = exponent_bits(number);
    if (exponent == 0) {
        return 0;
    }
    // The digits have 16 bits.
    int lost = last_bit - (exponent - 127 - 15);
    int digits = int(digits_of(number)) >> min(lost, 31);
    return number < 0.0 ? -digits : digits;
}

ivec4[3] to_fixed(vec3 corners[3], ivec3 last_bits) {
    ivec4 result[3];
    for (int corner = 0; corner < 3; corner++) {
        result[corner] = ivec4(0);
        for (int i = 0; i < 3; i++) {
            result[corner][i] = to_fixed(corners[corner][i], last_bits[i]);
        }
    }
    return result;
}

ivec3 last_bits(vec3 corners[3]) {
    ivec3 result;
    for (int i = 0; i < 3; i++) {
        result[i] = last_bit(corners[0][i], corners[1][i], corners[2][i]);
    }
    return result;
}

// S / Q and T / Q with 24 bits, and Q. If Q is 0 or less, the GE does not divide.
vec3 divide_by_q(ivec3 coordinates, ivec3 last_bits) {
    float q = to_number(coordinates.z, last_bits.z);
    if (q <= 0.0) {
        return vec3(0.0, 0.0, q);
    }
    float inverse_q = reciprocal(q);
    return vec3(
        product(to_number(coordinates.x, last_bits.x), inverse_q, 24),
        product(to_number(coordinates.y, last_bits.y), inverse_q, 24), shorten(q)
    );
}
