//! The only place for the rounding, the limits and the accumulator of the VME. All of this is a
//! `guess` until a measurement on a console. See docs/hardware/vme.md#arithmetic

use super::{
    element::{Element, Operation},
    fields::DEVICE,
    guess::Guess,
    memory::extend,
    sums::Terms,
};
use crate::fault::Fault;

/// The bits of a word.
const WORD: u32 = 24;

/// The accumulator of one element.
#[derive(Clone, Copy, Default)]
pub(super) struct Accumulator(i64);

impl Accumulator {
    pub(super) fn clear(&mut self) {
        self.0 = 0;
    }

    /// The result of one turn.
    pub(super) fn turn(&mut self, element: &Element, front: i32, back: i32) -> Result<i32, Fault> {
        if let Operation::Guess(guess) = element.operation {
            return guess
                .result(front, back)
                .ok_or(unknown_result(guess, front, back));
        }
        let back = i64::from(back);
        let product = i64::from(front) * back;
        self.0 = match element.operation {
            Operation::Nothing | Operation::Guess(_) => 0,
            Operation::Pass => back,
            Operation::ShiftByConstant => back >> element.constant,
            Operation::Sum => i64::from(front) + back,
            Operation::Product => product,
            Operation::NegatedProduct => -product,
            Operation::SumOfProducts => self.0.wrapping_add(product),
            Operation::LargestMagnitude => self.0.max(back.abs()),
        };
        Ok(finish(element, self.0))
    }
}

fn unknown_result(guess: Guess, front: i32, back: i32) -> Fault {
    Fault::Inputs {
        device: DEVICE,
        operation: guess.code(),
        reason: guess.reason(),
        front: front.cast_unsigned(),
        back: back.cast_unsigned(),
    }
}

/// The result of an element that multiplies.
pub(super) fn multiply(element: &Element, front: i32, back: i32) -> i32 {
    finish(element, i64::from(front) * i64::from(back))
}

/// Joins results that already have their shift and their limit.
pub(super) fn join(terms: Terms, results: &[i32]) -> i32 {
    let sum = terms.iter().zip(results);
    limit(
        sum.map(|(&term, result)| i64::from(term * *result)).sum(),
        WORD,
    )
}

pub(super) fn add(a: i32, b: i32) -> i32 {
    limit(i64::from(a) + i64::from(b), WORD)
}

fn limit(value: i64, bits: u32) -> i32 {
    let end = 1 << (bits - 1);
    value.clamp(-end, end - 1) as i32
}

fn finish(element: &Element, value: i64) -> i32 {
    let half = match element.shift {
        shift @ 1.. if element.rounds => 1 << (shift - 1),
        _ => 0,
    };
    let value = value.wrapping_add(half) >> element.shift;
    match element.limit {
        Some(bits) => limit(value, bits),
        None => extend(value as u32).cast_signed(),
    }
}
