//! Instructions that make a vector from more than one dot product. The last lane is the first
//! step, so it uses the prefixes.
//! See docs/hardware/vfpu.md#instructions-with-more-than-one-step.

use super::{
    Unknown, Vfpu,
    dot::dot,
    prefix::{Constant, Source},
    register::{Matrix, Size, Vector},
};
use crate::fpu::float::SIGN;

impl Vfpu {
    /// `vtfm` and `vhtfm`. `order` is the size of the matrix.
    /// See docs/hardware/vfpu.md#transforms.
    pub(super) fn transform(&mut self, instruction: u32, order: Size) -> Result<(), Unknown> {
        let prefixes = self.take_prefixes();
        let size = Size::of(instruction);
        let matrix = Matrix::new(instruction >> 8, order);
        let vector = Vector::new(instruction >> 16, order);
        let d = Vector::new(instruction, order).starting_as(size);
        if d.registers() & (matrix.registers() | vector.registers()) != 0 {
            return Err(Unknown);
        }
        let mut t = self.read(vector);
        t[size.lanes().min(order.lanes())..].fill(0);
        let last = order.lanes() - 1;
        let mut results = [None; 4];
        for (lane, line) in matrix.lines().enumerate() {
            let mut step = prefixes.only_if(lane == last);
            if size.lanes() < order.lanes() {
                step.t = step.t.with_constant(1 << last, Constant::One);
            }
            let (s, t) = step.select_for_dot(self.read(line), t, order)?;
            results[lane] = step.d.apply_to_single(dot(s, t));
        }
        self.write(d, results);
        Ok(())
    }

    /// `vcrsp` for a triple, and `vqmul` for the other sizes.
    pub(super) fn cross_or_quaternion_product(&mut self, instruction: u32) -> Result<(), Unknown> {
        let prefixes = self.take_prefixes();
        let size = Size::of(instruction);
        // We know the effect of S only for the sizes of the assembler.
        let is_s_known = matches!(size, Size::Triple | Size::Quad);
        if !is_s_known && prefixes.s != Source::NO_EFFECT {
            return Err(Unknown);
        }
        let [d, s, t] = [0, 8, 16].map(|bit| Vector::new(instruction >> bit, size));
        let is_cross = size == Size::Triple;
        let unknown_overlap = if is_cross {
            t.registers()
        } else {
            s.registers() | t.registers()
        };
        if d.registers() & unknown_overlap != 0 {
            return Err(Unknown);
        }
        self.ignore_prefix_t(prefixes.t, size)?;
        for lane in (0..size.lanes()).rev() {
            // Each step can change the operand S of the next step.
            let step = prefixes.only_if(lane == size.lanes() - 1);
            let mut s = step.s.select(self.read(s), size);
            let mut factors = quaternion_factors(lane, self.read(t));
            if is_cross {
                remove_missing_products(lane, &mut s, &mut factors);
            }
            let result = dot(s.map(Option::unwrap_or_default), factors);
            let result = step.d.apply_to_single(result);
            self.write(d.lane(lane), [result, None, None, None]);
        }
        Ok(())
    }

    /// A console ignored the prefix T in our recording. The rule for all other values is `inferred`,
    /// so they give a warning. See docs/hardware/vfpu.md#prefix-t-of-vcrsp-and-vqmul
    fn ignore_prefix_t(&mut self, t: Source, size: Size) -> Result<(), Unknown> {
        const NEGATIVE_Y: u32 = 0x2_00E4;
        const REVERSED: u32 = 0x1B;
        if !t.is_order_or_sign() {
            return Err(Unknown);
        }
        let is_recorded =
            matches!(size, Size::Triple | Size::Quad) && matches!(t.bits(), NEGATIVE_Y | REVERSED);
        if t != Source::NO_EFFECT && !is_recorded {
            self.warnings
                .add("ignored for vcrsp or vqmul the prefix T", t.bits());
        }
        Ok(())
    }
}

/// A cross product is a product of quaternions without `w`. A product with a missing lane is 0,
/// also if its other operand is infinity. T has its `w` at the lane of the result.
fn remove_missing_products(lane: usize, s: &mut [Option<u32>; 4], factors: &mut [u32; 4]) {
    s[lane] = None;
    for (s, factor) in s.iter().zip(factors) {
        if s.is_none() {
            *factor = 0;
        }
    }
}

fn quaternion_factors(lane: usize, [x, y, z, w]: [u32; 4]) -> [u32; 4] {
    match lane {
        0 => [w, z, y ^ SIGN, x],
        1 => [z ^ SIGN, w, x, y],
        2 => [y, x ^ SIGN, w, z],
        _ => [x ^ SIGN, y ^ SIGN, z ^ SIGN, w],
    }
}
