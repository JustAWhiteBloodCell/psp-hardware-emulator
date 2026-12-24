//! Instructions that calculate with different lanes of one vector.
//! See docs/hardware/vfpu.md#instructions-that-mix-the-lanes.

use super::{
    Unknown, Vfpu,
    number::{ONE, add, maximum, minimum, subtract},
    prefix::{Limit, Prefixes},
    register::{Size, Vector},
};

/// The values are bits 16 to 25 of the instructions.
pub mod operation {
    pub const VSRT1: u32 = 0x040;
    pub const VSRT2: u32 = 0x041;
    pub const VBFY1: u32 = 0x042;
    pub const VBFY2: u32 = 0x043;
    pub const VSOCP: u32 = 0x045;
    pub const VSRT3: u32 = 0x048;
    pub const VSRT4: u32 = 0x049;
}

impl Vfpu {
    pub(super) fn mix_lanes(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        prefixes.sources_must_have_no_effect()?;
        let size = Size::of(instruction);
        let [x, y, z, w] = self.read(Vector::new(instruction >> 8, size));
        let results = match (instruction >> 16 & 0x3FF, size) {
            // If the operands are equal, the second one is the result.
            (operation::VSRT1, Size::Quad) => {
                [minimum(y, x), maximum(y, x), minimum(w, z), maximum(w, z)]
            }
            (operation::VSRT2, Size::Quad) => {
                [minimum(w, x), minimum(z, y), maximum(z, y), maximum(w, x)]
            }
            (operation::VSRT3, Size::Quad) => {
                [maximum(x, y), minimum(x, y), maximum(z, w), minimum(z, w)]
            }
            (operation::VSRT4, Size::Quad) => {
                [maximum(x, w), maximum(y, z), minimum(y, z), minimum(x, w)]
            }
            (operation::VBFY1, Size::Pair | Size::Quad) => {
                [add(x, y), subtract(x, y), add(z, w), subtract(z, w)]
            }
            (operation::VBFY2, Size::Quad) => {
                [add(x, z), add(y, w), subtract(x, z), subtract(y, w)]
            }
            _ => return Err(Unknown),
        };
        self.write_lanes(instruction, prefixes.d, results);
        Ok(())
    }

    /// `vsocp`. The result has two times the lanes of the operand.
    pub(super) fn complements(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        prefixes.sources_must_have_no_effect()?;
        let size = Size::of(instruction);
        let result_size = match size {
            Size::Single => Size::Pair,
            Size::Pair => Size::Quad,
            Size::Triple | Size::Quad => return Err(Unknown),
        };
        let [x, y, ..] = self.read(Vector::new(instruction >> 8, size));
        let results = [subtract(ONE, x), add(0, x), subtract(ONE, y), add(0, y)];
        let d = prefixes.d.with_limit(Limit::From0);
        self.write(Vector::new(instruction, result_size), d.apply(results));
        Ok(())
    }
}
