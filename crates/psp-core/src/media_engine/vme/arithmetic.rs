//! The only place for the rounding, the limits and the accumulator of the VME. All of this is a
//! `guess` until a measurement on a console. See docs/hardware/vme.md#arithmetic

use super::{
    element::{Element, Operation},
    fields::ELEMENTS,
    memory::extend,
    sums::Terms,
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
            Operation::Nothing => 0,
            Operation::Pass => back,
            Operation::Product => product,
            Operation::NegatedProduct => -product,
            Operation::SumOfProducts => self.0.wrapping_add(product),
            Operation::LargestMagnitude => self.0.max(back.abs()),
        };
        finish(element, self.0)
    }
}

/// The result of an element that multiplies.
pub(super) fn multiply(element: &Element, front: i32, back: i32) -> i32 {
    finish(element, i64::from(front) * i64::from(back))
}

/// Joins results that already have their shift and their limit.
pub(super) fn join(terms: Terms, results: [i32; ELEMENTS]) -> i32 {
    let sum = terms.iter().zip(results);
    limit(sum.map(|(&term, result)| i64::from(term * result)).sum())
}

pub(super) fn add(a: i32, b: i32) -> i32 {
    limit(i64::from(a) + i64::from(b))
}

fn limit(value: i64) -> i32 {
    value.clamp(SMALLEST, LARGEST) as i32
}

fn finish(element: &Element, value: i64) -> i32 {
    let half = match element.shift {
        shift @ 1.. if element.rounds => 1 << (shift - 1),
        _ => 0,
    };
    let value = value.wrapping_add(half) >> element.shift;
    if element.saturates {
        limit(value)
    } else {
        extend(value as u32).cast_signed()
    }
}
