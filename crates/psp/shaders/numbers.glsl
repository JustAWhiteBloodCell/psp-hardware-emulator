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
