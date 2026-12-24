//! The special functions. See docs/hardware/vfpu.md#special-functions.

mod angles;
mod powers;
mod roots;
mod rotation;
mod segment;
mod tables;

use super::{
    Unknown, Vfpu,
    prefix::{Prefixes, Source},
    register::{Size, Vector},
};
use crate::fpu::float::SIGN;

/// Bits 16 to 25 of the instructions.
pub mod operation {
    pub const FIRST: u32 = VRCP;
    pub const VRCP: u32 = 0x010;
    pub const VRSQ: u32 = 0x011;
    pub const VSIN: u32 = 0x012;
    pub const VCOS: u32 = 0x013;
    pub const VEXP2: u32 = 0x014;
    pub const VLOG2: u32 = 0x015;
    pub const VSQRT: u32 = 0x016;
    pub const VASIN: u32 = 0x017;
    pub const VNRCP: u32 = 0x018;
    pub const VNSIN: u32 = 0x01A;
    pub const VREXP2: u32 = 0x01C;
    pub const LAST: u32 = VREXP2;
}

type Function = fn(u32) -> u32;

impl Vfpu {
    pub(super) fn special_function(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        let function: Function = match instruction >> 16 & 0x3FF {
            operation::VRCP => roots::reciprocal,
            operation::VRSQ => roots::reciprocal_root,
            operation::VSQRT => roots::square_root,
            operation::VNRCP => {
                s_must_have_no_effect(prefixes)?;
                |s| roots::reciprocal(s) ^ SIGN
            }
            operation::VSIN => angles::sine,
            operation::VCOS => angles::cosine,
            operation::VNSIN => {
                s_must_have_no_effect(prefixes)?;
                |s| angles::sine(s) ^ SIGN
            }
            operation::VASIN => angles::arcsine,
            operation::VEXP2 => powers::power,
            operation::VREXP2 => {
                s_must_have_no_effect(prefixes)?;
                |s| powers::power(s ^ SIGN)
            }
            operation::VLOG2 => powers::logarithm,
            _ => return Err(Unknown),
        };
        self.lane_after_lane_of_one(instruction, prefixes, function)
    }

    /// The last lane uses the prefixes. See docs/hardware/vfpu.md#vectors-and-prefixes.
    fn lane_after_lane_of_one(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
        function: Function,
    ) -> Result<(), Unknown> {
        let size = Size::of(instruction);
        let [d, s] = [0, 8].map(|bit| Vector::new(instruction >> bit, size));
        if s != d && s.registers() & d.registers() != 0 {
            return Err(Unknown);
        }
        let values = self.read(s);
        let last = size.lanes() - 1;
        let mut results = values.map(|value| Some(function(value)));
        let [operand, ..] = prefixes.s.select([values[last], 0, 0, 0], Size::Single);
        results[last] = prefixes.d.apply_to_single(operand.map_or(0, function));
        self.write(d, results);
        Ok(())
    }
}

/// These functions possibly use a part of the prefix S for their sign.
fn s_must_have_no_effect(prefixes: Prefixes) -> Result<(), Unknown> {
    if prefixes.s == Source::NO_EFFECT {
        Ok(())
    } else {
        Err(Unknown)
    }
}
