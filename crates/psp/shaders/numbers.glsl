// The numbers of the GE. They have 16 bits, and the first one is always 1.
// See docs/hardware/graphics-engine.md#precision-of-the-matrices

const int INFINITY = 0xFF << 23;

int exponent_bits(float number) {
    return floatBitsToInt(number) >> 23 & 0xFF;
}

// Removes the bits after the 16 bits.
float shorten(float number) {
    return intBitsToFloat(floatBitsToInt(number) & ~0xFF);
}

// digits * 2^exponent, with all bits of the digits. They have 24 bits or less. The GE has no numbers
// below 2^-126.
float to_number(int digits, int exponent) {
    if (digits == 0) {
        return 0.0;
    }
    uint size = uint(abs(digits));
    int first_bit = findMSB(size);
    exponent += first_bit + 127;
    if (exponent <= 0) {
        return 0.0;
    }
    int bits = int(size << (23 - first_bit)) & 0x7FFFFF;
    bits = exponent >= 0xFF ? INFINITY : exponent << 23 | bits;
    return intBitsToFloat(digits < 0 ? bits | 1 << 31 : bits);
}

// The first 16 bits of a number, without its sign.
uint digits_of(float number) {
    return uint(floatBitsToInt(number) >> 8 & 0x7FFF | 0x8000);
}

float with_sign(float size, bool is_negative) {
    return is_negative ? -size : size;
}

// The product of two numbers with 16 bits. It keeps this number of bits, 24 or less.
float product(float first, float second, int bits) {
    ivec2 exponents = ivec2(exponent_bits(first), exponent_bits(second));
    if (min(exponents.x, exponents.y) == 0) {
        return 0.0;
    }
    uint digits = digits_of(first) * digits_of(second);
    int lost = findMSB(digits) + 1 - bits;
    float size = to_number(int(digits >> lost), exponents.x + exponents.y - 2 * (127 + 15) + lost);
    return with_sign(size, (floatBitsToInt(first) ^ floatBitsToInt(second)) < 0);
}

float multiply(float first, float second) {
    return product(first, second, 16);
}

// The smaller number loses the bits below the last bit of the larger one. The sum is exact.
float add(float first, float second) {
    ivec2 exponents = ivec2(exponent_bits(first), exponent_bits(second));
    int largest = max(exponents.x, exponents.y);
    ivec2 digits = ivec2(digits_of(first), digits_of(second)) >> min(largest - exponents, 31);
    digits = mix(digits, ivec2(0), equal(exponents, ivec2(0)));
    digits *= ivec2(floatBitsToInt(first) < 0 ? -1 : 1, floatBitsToInt(second) < 0 ? -1 : 1);
    return to_number(digits.x + digits.y, largest - 127 - 15);
}

// The part of the table for this number.
int reciprocal_part(float number) {
    return int(digits_of(number)) >> 8 & 0x7F;
}

// 1 / number from its part of the table. See docs/hardware/graphics-engine.md#division-by-w
float reciprocal(float number, ivec2 part) {
    int digits = int(digits_of(number));
    int result = (part.x * 64 + 63 + part.y * (digits & 0xFF)) >> 7;
    float size = to_number(result, 127 - exponent_bits(number) - 16);
    return with_sign(size, floatBitsToInt(number) < 0);
}
