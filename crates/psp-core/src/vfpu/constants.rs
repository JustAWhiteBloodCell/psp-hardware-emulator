//! Instructions that load constants. See docs/hardware/vfpu.md#constants.

use super::{
    Unknown, Vfpu, half,
    prefix::{ALL_LANES, Constant, Prefixes, Source},
    register::{Size, Vector},
};

/// The other numbers of `vcst` give 0.
const CONSTANTS: [u32; 20] = [
    0,
    0x7F7F_FFFF, // The largest number
    0x3FB5_04F3, // sqrt(2)
    0x3F35_04F3, // sqrt(1/2)
    0x3F90_6EBB, // 2 / sqrt(pi)
    0x3F22_F983, // 2 / pi
    0x3EA2_F983, // 1 / pi
    0x3F49_0FDB, // pi / 4
    0x3FC9_0FDB, // pi / 2
    0x4049_0FDB, // pi
    0x402D_F854, // e
    0x3FB8_AA3B, // log2(e)
    0x3EDE_5BD9, // log10(e)
    0x3F31_7218, // ln(2)
    0x4013_5D8E, // ln(10)
    0x40C9_0FDB, // 2 * pi
    0x3F06_0A92, // pi / 6
    0x3E9A_209B, // log10(2)
    0x4054_9A78, // log2(10)
    0x3F5D_B3D7, // sqrt(3) / 2
];

impl Vfpu {
    /// `vzero` and `vone`.
    pub(super) fn fill(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
        constant: Constant,
    ) -> Result<(), Unknown> {
        self.load(instruction, prefixes, |s| {
            s.with_constant(ALL_LANES, constant)
        })
    }

    /// `vidt`. The line of the register in its matrix gives the lane that is 1.
    pub(super) fn identity_line(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        let size = Size::of(instruction);
        let lane = match size {
            Size::Pair => Vector::new(instruction, size).line() & 1,
            Size::Quad => Vector::new(instruction, size).line(),
            Size::Single | Size::Triple => return Err(Unknown),
        };
        self.load(instruction, prefixes, |s| {
            s.with_constant(ALL_LANES, Constant::Zero)
                .with_constant(1 << lane, Constant::One)
        })
    }

    fn load(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
        change: impl Fn(Source) -> Source,
    ) -> Result<(), Unknown> {
        has_no_operand(instruction)?;
        let results = change(prefixes.s).apply([0; 4], Size::of(instruction))?;
        self.write_lanes(instruction, prefixes.d, results);
        Ok(())
    }

    /// `vcst`.
    pub(super) fn load_constant(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        has_no_operand(instruction)?;
        let number = (instruction >> 16 & 0x1F) as usize;
        let constant = CONSTANTS.get(number).copied().unwrap_or_default();
        self.write_lanes(instruction, prefixes.d, [constant; 4]);
        Ok(())
    }

    /// `viim` and `vfim`.
    pub(super) fn load_immediate(&mut self, instruction: u32) {
        let prefixes = self.take_prefixes();
        let register = Vector::new(instruction >> 16, Size::Single);
        let value = prefixes.d.apply_to_single(immediate(instruction));
        self.write(register, [value, None, None, None]);
    }
}

/// The number in `viim` or `vfim`.
pub fn immediate(instruction: u32) -> u32 {
    const HALF_PRECISION: u32 = 1 << 23;
    let immediate = instruction as u16;
    if instruction & HALF_PRECISION != 0 {
        half::to_single(immediate.into())
    } else {
        // A number with 16 bits is always exact, so the host has no effect.
        f32::from(immediate as i16).to_bits()
    }
}

fn has_no_operand(instruction: u32) -> Result<(), Unknown> {
    if instruction & 0x7F00 == 0 {
        Ok(())
    } else {
        Err(Unknown)
    }
}
