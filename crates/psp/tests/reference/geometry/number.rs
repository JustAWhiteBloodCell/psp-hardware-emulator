//! The numbers of the GE. See docs/hardware/graphics-engine.md#precision-of-the-matrices

/// A zero has no exponent.
pub fn exponent(number: f32) -> Option<i32> {
    let bits = (number.to_bits() >> 23 & 0xFF) as i32;
    (bits != 0).then_some(bits - 127)
}

/// The GE has numbers with 16 bits, and none below 2^-126.
pub fn shorten(number: f32) -> f32 {
    if exponent(number).is_none() {
        return 0.0;
    }
    f32::from_bits(number.to_bits() & 0xFFFF_FF00)
}

/// The table of the renderer, because the numbers are measurements.
const TABLE: &str = include_str!("../../../shaders/reciprocal.glsl");

/// The product with 16 bits. An `f64` has all bits of it.
pub fn multiply(first: f32, second: f32) -> f32 {
    let product = f64::from(shorten(first)) * f64::from(shorten(second));
    // An f64 has 52 bits after the first one, and the GE has 15.
    let short = f64::from_bits(product.to_bits() >> 37 << 37);
    shorten(short as f32)
}

/// The smaller number loses the bits below the last bit of the larger one. The sum is exact.
pub fn add(first: f32, second: f32) -> f32 {
    let (first, second) = (shorten(first), shorten(second));
    let Some(largest) = exponent(first).max(exponent(second)) else {
        return 0.0;
    };
    let last_bit = 2.0_f64.powi(largest - 15);
    let cut = |number: f32| (f64::from(number) / last_bit).trunc();
    ((cut(first) + cut(second)) * last_bit) as f32
}

/// See docs/hardware/graphics-engine.md#division-by-w
pub fn reciprocal(number: f32) -> f32 {
    let digits = number.to_bits() >> 8 & 0x7FFF;
    let [start, slope] = table_entry((digits >> 8) as usize);
    let steps = f64::from(digits & 0xFF);
    let result = (start / 2.0 + 63.0 / 128.0 + slope * steps / 128.0).floor() / 65536.0;
    let size = 2.0_f64.powi(-exponent(number).unwrap_or(0));
    shorten((result * size).copysign(f64::from(number)) as f32)
}

fn table_entry(index: usize) -> [f64; 2] {
    let entry = TABLE.split("ivec2(").nth(index + 1).unwrap();
    let mut numbers = entry.split(')').next().unwrap().split(", ");
    [(); 2].map(|()| numbers.next().unwrap().parse().unwrap())
}
