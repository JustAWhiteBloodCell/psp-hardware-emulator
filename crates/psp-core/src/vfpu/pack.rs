//! Conversions that change the number of lanes. See docs/hardware/vfpu.md#conversions.

use super::{
    Unknown, Vfpu, half,
    prefix::Prefixes,
    register::{Size, Vector},
};
use crate::fpu::float::is_negative;

/// The values are bits 16 to 25 of the instructions.
pub mod operation {
    pub const FIRST: u32 = VF2H;
    pub const VF2H: u32 = 0x032;
    pub const VH2F: u32 = 0x033;
    pub const VUC2IFS: u32 = 0x038;
    pub const VC2I: u32 = 0x039;
    pub const VUS2I: u32 = 0x03A;
    pub const VS2I: u32 = 0x03B;
    pub const VI2UC: u32 = 0x03C;
    pub const VI2C: u32 = 0x03D;
    pub const VI2US: u32 = 0x03E;
    pub const VI2S: u32 = 0x03F;
    pub const LAST: u32 = VI2S;
    pub const VT4444: u32 = 0x059;
    pub const VT5551: u32 = 0x05A;
    pub const VT5650: u32 = 0x05B;
}

type Operation = fn(u32) -> u32;

impl Vfpu {
    /// The operand has the size of the instruction.
    pub(super) fn pack_or_unpack(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        let size = Size::of(instruction);
        let operand = self.read(Vector::new(instruction >> 8, size));
        // For an outside lane, the console repeats a value of an earlier instruction.
        let s = prefixes.s.apply(operand, size)?;
        let (result_size, results) = match instruction >> 16 & 0x3FF {
            operation::VF2H => pack_halves(s, size, half::from_single)?,
            operation::VI2US => pack_halves(s, size, |s| without_negative(s) >> 15)?,
            operation::VI2S => pack_halves(s, size, |s| s >> 16)?,
            operation::VH2F => unpack_halves(s, size, half::to_single)?,
            operation::VUS2I => unpack_halves(s, size, |half| half << 15)?,
            operation::VS2I => unpack_halves(s, size, |half| half << 16)?,
            operation::VUC2IFS => unpack_bytes(s, size, |byte| (byte * 0x0101_0101) >> 1)?,
            operation::VC2I => unpack_bytes(s, size, |byte| byte << 24)?,
            operation::VI2UC => pack_bytes(s, size, |s| without_negative(s) >> 23)?,
            operation::VI2C => pack_bytes(s, size, |s| s >> 24)?,
            operation::VT4444 => pack_colors(s, size, color_4444)?,
            operation::VT5551 => pack_colors(s, size, color_5551)?,
            operation::VT5650 => pack_colors(s, size, color_5650)?,
            _ => return Err(Unknown),
        };
        let d = Vector::new(instruction, result_size);
        self.write(d, prefixes.d.apply(results));
        Ok(())
    }
}

type Results = Result<(Size, [u32; 4]), Unknown>;

fn pack_halves(s: [u32; 4], size: Size, operation: Operation) -> Results {
    let result_size = match size {
        Size::Pair => Size::Single,
        Size::Quad => Size::Pair,
        Size::Single | Size::Triple => return Err(Unknown),
    };
    let [x, y, z, w] = s.map(operation);
    Ok((result_size, [y << 16 | x, w << 16 | z, 0, 0]))
}

fn unpack_halves(s: [u32; 4], size: Size, operation: Operation) -> Results {
    let result_size = match size {
        Size::Single => Size::Pair,
        Size::Pair => Size::Quad,
        Size::Triple | Size::Quad => return Err(Unknown),
    };
    let [x, y, ..] = s;
    let halves = [x & 0xFFFF, x >> 16, y & 0xFFFF, y >> 16];
    Ok((result_size, halves.map(operation)))
}

fn pack_bytes(s: [u32; 4], size: Size, operation: Operation) -> Results {
    if size != Size::Quad {
        return Err(Unknown);
    }
    let bytes = s.map(|value| operation(value) as u8);
    Ok((Size::Single, [u32::from_le_bytes(bytes), 0, 0, 0]))
}

/// The console also accepts the size of the result.
fn unpack_bytes([x, ..]: [u32; 4], size: Size, operation: Operation) -> Results {
    if !matches!(size, Size::Single | Size::Quad) {
        return Err(Unknown);
    }
    let bytes = x.to_le_bytes().map(u32::from);
    Ok((Size::Quad, bytes.map(operation)))
}

fn pack_colors(s: [u32; 4], size: Size, operation: Operation) -> Results {
    if size != Size::Quad {
        return Err(Unknown);
    }
    pack_halves(s, size, operation)
}

fn without_negative(integer: u32) -> u32 {
    if is_negative(integer) { 0 } else { integer }
}

fn color_4444(color: u32) -> u32 {
    color >> 4 & 0xF | color >> 8 & 0xF0 | color >> 12 & 0xF00 | color >> 16 & 0xF000
}

fn color_5551(color: u32) -> u32 {
    color >> 3 & 0x1F | color >> 6 & 0x3E0 | color >> 9 & 0x7C00 | color >> 16 & 0x8000
}

fn color_5650(color: u32) -> u32 {
    color >> 3 & 0x1F | color >> 5 & 0x7E0 | color >> 8 & 0xF800
}
