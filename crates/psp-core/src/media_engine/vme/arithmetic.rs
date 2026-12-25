//! The only place for the rounding, the limits and the accumulator of the VME. All of this is a
//! `guess` until a measurement on a console. See docs/hardware/vme.md#arithmetic

use super::{
    memory::extend,
    program::{Element, Operation},
};

/// The largest value of a word, which has 24 bits.
const LARGEST: i64 = (1 << 23) - 1;
const SMALLEST: i64 = -(1 << 23);

/// The accumulator of one element.
#[derive(Clone, Copy, Default)]
pub(super) struct Accumulator(i64);

impl Accumulator {
    pub(super) fn clear(&mut self) {
        self.0 = 0;
    }

    /// The result of one turn.
    pub(super) fn turn(&mut self, element: &Element, front: i32, back: i32) -> i32 {
        let back = i64::from(back);
        let product = i64::from(front) * back;
        self.0 = match element.operation {
            Operation::Pass => back,
            Operation::Product => product,
            Operation::SumOfProducts => self.0.wrapping_add(product),
            Operation::LargestMagnitude => self.0.max(back.abs()),
        };
        finish(element, self.0)
    }
}

fn finish(element: &Element, value: i64) -> i32 {
    let half = match element.shift {
        shift @ 1.. if element.rounds => 1 << (shift - 1),
        _ => 0,
    };
    let value = value.wrapping_add(half) >> element.shift;
    if element.saturates {
        value.clamp(SMALLEST, LARGEST) as i32
    } else {
        extend(value as u32).cast_signed()
    }
}
