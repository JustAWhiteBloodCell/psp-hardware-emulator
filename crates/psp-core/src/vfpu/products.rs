//! Instructions that make a vector from more than one dot product. The last lane is the first
//! step, so it uses the prefixes.
//! See docs/hardware/vfpu.md#instructions-with-more-than-one-step.

use super::{
    Unknown, Vfpu,
    dot::dot,
    prefix::{Constant, Prefixes},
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
            let mut step = Prefixes::default();
            if lane == last {
                step = prefixes;
            }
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
        let mut prefixes = self.take_prefixes();
        prefixes.sources_must_have_no_effect()?;
        let size = Size::of(instruction);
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
        for lane in (0..size.lanes()).rev() {
            // Each step can change the operand S of the next step.
            let (s, t) = (self.read(s), self.read(t));
            let result = if is_cross {
                cross_product_lane(lane, s, t)
            } else {
                dot(s, quaternion_factors(lane, t))
            };
            let result = std::mem::take(&mut prefixes).d.apply_to_single(result);
            self.write(d.lane(lane), [result, None, None, None]);
        }
        Ok(())
    }
}

/// The lane of the operands with the same number has no effect, also if it is infinity.
fn cross_product_lane(lane: usize, s: [u32; 4], t: [u32; 4]) -> u32 {
    let (next, previous) = ((lane + 1) % 3, (lane + 2) % 3);
    let negative = t[next] ^ SIGN;
    dot([s[next], s[previous], 0, 0], [t[previous], negative, 0, 0])
}

fn quaternion_factors(lane: usize, [x, y, z, w]: [u32; 4]) -> [u32; 4] {
    match lane {
        0 => [w, z, y ^ SIGN, x],
        1 => [z ^ SIGN, w, x, y],
        2 => [y, x ^ SIGN, w, z],
        _ => [x ^ SIGN, y ^ SIGN, z ^ SIGN, w],
    }
}
