//! One matrix for a vertex, with the precision of the GE.
//! See docs/hardware/graphics-engine.md#precision-of-the-matrices

/// Four columns with X, Y, Z and W.
pub type Matrix = [[f32; 4]; 4];

/// The matrix that does the work of `first` and then of `second`.
pub fn combine(first: &Matrix, second: &Matrix) -> Matrix {
    first.map(|column| {
        std::array::from_fn(|row| sum([0, 1, 2, 3].map(|k| Term::new(column[k], second[k][row]))))
    })
}

/// A product is `number` * 2^`exponent`.
#[derive(Clone, Copy)]
struct Term {
    number: i32,
    exponent: i32,
}

impl Term {
    /// The numbers of the GE have 16 bits, so the product fits. It keeps 16 or 17 bits.
    fn new(first: f32, second: f32) -> Option<Self> {
        let (first, second) = (first.to_bits(), second.to_bits());
        let [first_exponent, second_exponent] = [first, second].map(|bits| bits >> 23 & 0xFF);
        if first_exponent == 0 || second_exponent == 0 {
            return None;
        }
        let digits = |bits: u32| bits >> 8 & 0x7FFF | 0x8000;
        let number = ((digits(first) * digits(second)) >> 15) as i32;
        Some(Self {
            number: if (first ^ second) >> 31 == 0 {
                number
            } else {
                -number
            },
            exponent: (first_exponent + second_exponent) as i32 - 2 * 127 - 15,
        })
    }
}

/// All terms lose the bits below the last bit of the largest term.
fn sum(terms: [Option<Term>; 4]) -> f32 {
    let terms = || terms.iter().flatten();
    let Some(exponent) = terms().map(|term| term.exponent).max() else {
        return 0.0;
    };
    let shorten = |term: &Term| {
        let digits = term.number.abs() >> (exponent - term.exponent).min(31);
        digits * term.number.signum()
    };
    to_number(terms().map(shorten).sum(), exponent)
}

/// Keeps 16 bits. The GE has no numbers below 2^-126.
fn to_number(sum: i32, exponent: i32) -> f32 {
    if sum == 0 {
        return 0.0;
    }
    let digits = sum.unsigned_abs();
    let first_bit = digits.ilog2();
    let exponent = exponent + first_bit as i32 + 127;
    if exponent <= 0 {
        return 0.0;
    }
    let sign = sum as u32 & 1 << 31;
    if exponent >= 0xFF {
        return f32::from_bits(sign | f32::INFINITY.to_bits());
    }
    let digits = (digits << (31 - first_bit)) >> 16 & 0x7FFF;
    f32::from_bits(sign | (exponent as u32) << 23 | digits << 8)
}
