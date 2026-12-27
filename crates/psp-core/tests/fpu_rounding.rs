//! Compares the rounding with a simple reference, which rounds two times. The console gives the
//! results in `fpu_arithmetic.rs`. See docs/hardware/fpu.md#denormal-results

mod fpu_program;
use fpu_program::{MUL, single, transfer};
use psp_core::fpu::Fpu;

const SIGN: u32 = 1 << 31;
const INFINITY: u32 = 0x7F80_0000;
const LOWEST_EXPONENT: i32 = -149;
const INEXACT: u32 = 1;
const UNDERFLOW: u32 = 1 << 1;
const OVERFLOW: u32 = 1 << 2;
const FLUSH: u32 = 1 << 24;
const UNDERFLOW_ENABLE: u32 = 1 << 8;
/// The bits 0 and 1 of the status select the rounding: nearest, zero, up and down.
const MODES: u32 = 4;

/// An exact number: `significand * 2^exponent`.
#[derive(Clone, Copy)]
struct Exact {
    is_negative: bool,
    significand: u64,
    exponent: i32,
}

fn unpack(bits: u32) -> (u64, i32) {
    let biased = (bits >> 23 & 0xFF) as i32;
    let hidden = if biased == 0 { 0 } else { 1 << 23 };
    let significand = u64::from(bits & 0x007F_FFFF | hidden);
    (significand, biased.max(1) - 1 + LOWEST_EXPONENT)
}

impl Exact {
    fn product(a: u32, b: u32) -> Self {
        let ((x, x_exponent), (y, y_exponent)) = (unpack(a), unpack(b));
        Self {
            is_negative: (a ^ b) & SIGN != 0,
            significand: x * y,
            exponent: x_exponent + y_exponent,
        }
    }

    fn top(self) -> i32 {
        63 - self.significand.leading_zeros() as i32 + self.exponent
    }

    /// The significand in units of `2^exponent`, and if it lost bits.
    fn in_units(self, exponent: i32, mode: u32) -> (u64, bool) {
        let shift = exponent - self.exponent;
        if shift <= 0 {
            return (self.significand << -shift, false);
        }
        let value = u128::from(self.significand);
        let shift = shift.min(100) as u32;
        let (kept, rest) = ((value >> shift) as u64, value & ((1 << shift) - 1));
        let half = 1 << (shift - 1);
        let is_up = match mode {
            0 => rest > half || rest == half && kept & 1 == 1,
            1 => false,
            2 => rest != 0 && !self.is_negative,
            _ => rest != 0 && self.is_negative,
        };
        (kept + u64::from(is_up), rest != 0)
    }

    /// The bits of the result and its exceptions. It always rounds first with no limit for the
    /// exponent, to know if the result is tiny.
    fn round(self, status: u32) -> (u32, u32) {
        let mode = status & 3;
        let sign = if self.is_negative { SIGN } else { 0 };
        let (kept, _) = self.in_units(self.top() - 23, mode);
        let is_tiny = self.top() + i32::from(kept == 1 << 24) < -126;
        if is_tiny && status & FLUSH != 0 {
            return (sign, UNDERFLOW | INEXACT);
        }
        let exponent = (self.top() - 23).max(LOWEST_EXPONENT);
        let (kept, is_inexact) = self.in_units(exponent, mode);
        let magnitude = ((exponent - LOWEST_EXPONENT) as u64 * (1 << 23) + kept) as u32;
        if magnitude >= INFINITY {
            let is_infinite = [true, false, !self.is_negative, self.is_negative][mode as usize];
            let magnitude = if is_infinite { INFINITY } else { INFINITY - 1 };
            return (sign | magnitude, OVERFLOW | INEXACT);
        }
        let is_underflow = is_tiny && (is_inexact || status & UNDERFLOW_ENABLE != 0);
        let exceptions =
            if is_inexact { INEXACT } else { 0 } | if is_underflow { UNDERFLOW } else { 0 };
        (sign | magnitude, exceptions)
    }
}

/// `mul.s` for all modes. The underflow exception, if it is enabled, keeps the old result.
fn compare(a: u32, b: u32) {
    const CONTROL: u32 = 31;
    const OLD: u32 = 0x1234_5678;
    for options in [0, FLUSH, UNDERFLOW_ENABLE, FLUSH | UNDERFLOW_ENABLE] {
        for status in (0..MODES).map(|mode| mode | options) {
            let (result, exceptions) = Exact::product(a, b).round(status);
            let mut fpu = Fpu::new();
            fpu.set_register(0, a);
            fpu.set_register(1, b);
            fpu.set_register(2, OLD);
            fpu.execute(transfer(6, CONTROL), status).unwrap();
            let is_complete = fpu.execute(single(MUL), 0).is_ok();
            let name = format!("{a:#x} * {b:#x}, status {status:#x}");
            let traps = exceptions & UNDERFLOW != 0 && status & UNDERFLOW_ENABLE != 0;
            assert_eq!(is_complete, !traps, "{name}");
            let expected = if traps { OLD } else { result };
            assert_eq!(fpu.register(2), expected, "{name}");
            assert_eq!(cause(&mut fpu), exceptions, "{name}");
        }
    }
}

fn cause(fpu: &mut Fpu) -> u32 {
    match fpu.execute(transfer(2, 31), 0) {
        Ok(psp_core::fpu::Action::WriteCpuRegister(status)) => status >> 12 & 0x3F,
        other => panic!("{other:?}"),
    }
}

const FRACTIONS: [u32; 6] = [0, 1, 0x3F_FFFF, 0x40_0000, 0x7F_FFFE, 0x7F_FFFF];

/// The product is on each side of the smallest normal number, of the smallest denormal and of the
/// largest number.
#[test]
fn each_exponent_with_the_limits_of_the_fractions() {
    const TOPS: [i32; 11] = [-151, -150, -149, -128, -127, -126, -125, 0, 126, 127, 128];
    for first in 0..255 {
        for top in TOPS {
            // An exponent of 0 has the same unit as 1.
            let second = top + 2 * 127 - first;
            if !(0..255).contains(&second) {
                continue;
            }
            for (x, y) in FRACTIONS.iter().flat_map(|x| FRACTIONS.map(|y| (*x, y))) {
                let (a, b) = ((first as u32) << 23 | x, (second as u32) << 23 | y);
                if a != 0 && b != 0 {
                    compare(a, b);
                    compare(a | SIGN, b);
                }
            }
        }
    }
}

#[test]
fn pseudo_random_numbers() {
    let mut state = 0x0123_4567_89AB_CDEF_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 16) as u32
    };
    let is_finite = |bits: u32| bits & !SIGN != 0 && bits & INFINITY != INFINITY;
    for _ in 0..200_000 {
        let (a, b) = (next(), next());
        // In half of the pairs, the product is near the smallest normal number.
        let near = (254 - 126 - (a >> 23 & 0xFF) as i32).clamp(0, 254) as u32;
        for b in [b, b & !INFINITY | near << 23] {
            if is_finite(a) && is_finite(b) {
                compare(a, b);
            }
        }
    }
}
