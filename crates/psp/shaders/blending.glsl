// Mixes the new color with the old color.
// See docs/hardware/graphics-engine.md#blending, #dithering and #logic-operations

// The first two factors are the color of the other side, and its inverse.
ivec3 blend_factor(int number, ivec3 other, ivec3 fixed_color, int new_alpha, int old_alpha) {
    switch (number) {
        case 0: return other;
        case 1: return 255 - other;
        case 2: return ivec3(new_alpha);
        case 3: return ivec3(255 - new_alpha);
        case 4: return ivec3(old_alpha);
        case 5: return ivec3(255 - old_alpha);
        case 6: return ivec3(2 * new_alpha);
        case 7: return ivec3(255 - min(2 * new_alpha, 255));
        case 8: return ivec3(2 * old_alpha);
        case 9: return ivec3(255 - min(2 * old_alpha, 255));
        default: return fixed_color;
    }
}

ivec3 multiply(ivec3 color, ivec3 factor) {
    return (2 * color + 1) * (2 * factor + 1) / 1024;
}

ivec3 blend(ivec4 new, ivec4 old) {
    ivec3 from_new = multiply(
        new.rgb, blend_factor(source_factor, old.rgb, fixed_source, new.a, old.a));
    ivec3 from_old = multiply(
        old.rgb, blend_factor(destination_factor, new.rgb, fixed_destination, new.a, old.a));
    switch (blend_operation) {
        case 0: return from_new + from_old;
        case 1: return from_new - from_old;
        case 2: return from_old - from_new;
        case 3: return min(new.rgb, old.rgb);
        case 4: return max(new.rgb, old.rgb);
        case 5: return abs(new.rgb - old.rgb);
        default: return new.rgb;
    }
}

ivec3 apply_logic(ivec3 new, ivec3 old) {
    switch (logic_operation) {
        case 0: return ivec3(0);
        case 1: return new & old;
        case 2: return new & ~old;
        case 3: return new;
        case 4: return ~new & old;
        case 5: return old;
        case 6: return new ^ old;
        case 7: return new | old;
        case 8: return ~(new | old);
        case 9: return ~(new ^ old);
        case 10: return ~old;
        case 11: return new | ~old;
        case 12: return ~new;
        case 13: return ~new | old;
        case 14: return ~(new & old);
        default: return ivec3(255);
    }
}

// The result has 8 bits for each color.
ivec3 mix_with_old_color(ivec4 new, ivec4 old) {
    ivec2 pixel = ivec2(gl_FragCoord.xy) & 3;
    ivec3 mixed = blend(new, old) + dither[pixel.y][pixel.x];
    return apply_logic(clamp(mixed, 0, 255), old.rgb) & 255;
}
