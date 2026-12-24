//! `vrot`. See docs/hardware/vfpu.md#rotations.

use super::angles;
use crate::{
    fpu::float::SIGN,
    vfpu::{
        Unknown, Vfpu,
        register::{Size, Vector},
    },
};

impl Vfpu {
    pub(in crate::vfpu) fn rotate(&mut self, instruction: u32) -> Result<(), Unknown> {
        self.take_prefixes().must_have_no_effect()?;
        let size = Size::of(instruction);
        let d = Vector::new(instruction, size);
        let s = Vector::new(instruction >> 8, Size::Single);
        if size == Size::Single || d.registers() & s.registers() != 0 {
            return Err(Unknown);
        }
        let [angle, ..] = self.read(s);
        self.write(d, line(instruction >> 16, angle).map(Some));
        Ok(())
    }
}

/// A line of a rotation matrix. The field selects the lanes.
fn line(field: u32, angle: u32) -> [u32; 4] {
    let cosine_lane = (field & 3) as usize;
    let sine_lane = (field >> 2 & 3) as usize;
    let sign = if field >> 4 & 1 != 0 { SIGN } else { 0 };
    let sine = angles::sine(angle) ^ sign;
    let mut lanes = [0; 4];
    if sine_lane == cosine_lane {
        lanes = [sine; 4];
    }
    lanes[sine_lane] = sine;
    lanes[cosine_lane] = angles::cosine(angle);
    lanes
}
