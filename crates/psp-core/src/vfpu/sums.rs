//! Instructions that make one sum from all lanes. See docs/hardware/vfpu.md#dot-product.

use super::{
    Unknown, Vfpu,
    dot::dot,
    prefix::{ALL_LANES, Constant, Destination, Prefixes},
    register::{Size, Vector},
};

impl Vfpu {
    /// `vdot`.
    pub(super) fn dot_product(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        let size = Size::of(instruction);
        let s = self.read(Vector::new(instruction >> 8, size));
        let t = self.read(Vector::new(instruction >> 16, size));
        let (s, t) = prefixes.select_for_dot(s, t, size)?;
        self.write_sum(instruction, prefixes.d, dot(s, t));
        Ok(())
    }

    /// `vhdp`. The last lane of S is always 1.
    pub(super) fn homogeneous_dot_product(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        let last_lane = 1 << (Size::of(instruction).lanes() - 1);
        let s = prefixes.s.with_constant(last_lane, Constant::One);
        self.dot_product(instruction, Prefixes { s, ..prefixes })
    }

    /// `vdet`.
    pub(super) fn determinant(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        const LANE_Y: u32 = 1 << 1;
        let t = prefixes.t.with_lanes([1, 0]).with_negative(LANE_Y);
        self.dot_product(instruction, Prefixes { t, ..prefixes })
    }

    /// `vfad`.
    pub(super) fn sum_of_lanes(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        if Size::of(instruction) == Size::Single {
            return Err(Unknown);
        }
        self.dot_with_constant(instruction, prefixes, Constant::One)
    }

    /// `vavg`.
    pub(super) fn average(&mut self, instruction: u32, prefixes: Prefixes) -> Result<(), Unknown> {
        let part = match Size::of(instruction) {
            Size::Single => return Err(Unknown),
            Size::Pair => Constant::Half,
            Size::Triple => Constant::Third,
            Size::Quad => Constant::Quarter,
        };
        self.dot_with_constant(instruction, prefixes, part)
    }

    fn dot_with_constant(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
        constant: Constant,
    ) -> Result<(), Unknown> {
        let size = Size::of(instruction);
        let s = self.read(Vector::new(instruction >> 8, size));
        let t = prefixes.t.with_constant(ALL_LANES, constant);
        let (s, t) = Prefixes { t, ..prefixes }.select_for_dot(s, [0; 4], size)?;
        self.write_sum(instruction, prefixes.d, dot(s, t));
        Ok(())
    }

    fn write_sum(&mut self, instruction: u32, d: Destination, sum: u32) {
        let register = Vector::new(instruction, Size::Single);
        self.write(register, [d.apply_to_single(sum), None, None, None]);
    }
}
