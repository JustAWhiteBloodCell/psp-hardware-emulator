//! The moves and the prefix instructions. See docs/hardware/vfpu.md#moves.

use super::{
    Action, Unknown, Vfpu,
    control::number,
    prefix::Prefixes,
    register::{Size, Vector},
};

/// Bits 21 to 25 of the moves from and to the CPU registers, and of the branches.
const FROM_VFPU: u32 = 3;
const TO_VFPU: u32 = 7;
const BRANCH: u32 = 8;
const CONTROL: u32 = 1 << 7;

impl Vfpu {
    /// `mfv`, `mtv`, `mfvc`, `mtvc` and the branches.
    pub(super) fn coprocessor_instruction(
        &mut self,
        instruction: u32,
        rt: u32,
    ) -> Result<Action, Unknown> {
        if instruction >> 21 & 0x1F == BRANCH {
            return Ok(self.branch(instruction));
        }
        if instruction & 0xFF00 != 0 {
            return Err(Unknown);
        }
        let number = instruction & 0x7F;
        let is_control = instruction & CONTROL != 0;
        let register = Vector::new(number, Size::Single);
        match instruction >> 21 & 0x1F {
            FROM_VFPU if is_control => {
                return Ok(Action::WriteCpuRegister(self.control.read(number)));
            }
            FROM_VFPU => return Ok(Action::WriteCpuRegister(self.read(register)[0])),
            TO_VFPU if is_control => self.control.write(number, rt)?,
            TO_VFPU => self.write_single(register, rt),
            _ => return Err(Unknown),
        }
        Ok(Action::Continue)
    }

    /// `vpfxs`, `vpfxt`, `vpfxd`, `viim` and `vfim`.
    pub(super) fn prefix_instruction(&mut self, instruction: u32) -> Result<(), Unknown> {
        let number = match instruction >> 24 & 3 {
            0 => number::PREFIX_S,
            1 => number::PREFIX_T,
            2 => number::PREFIX_D,
            _ => {
                self.load_immediate(instruction);
                return Ok(());
            }
        };
        self.control.write(number, instruction & 0x00FF_FFFF)
    }

    /// `vmov`.
    pub(super) fn move_vector(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        let size = Size::of(instruction);
        let source = self.read(Vector::new(instruction >> 8, size));
        self.write_lanes(instruction, prefixes.d, prefixes.s.apply(source, size)?);
        Ok(())
    }

    /// `vmfvc`.
    pub(super) fn move_from_control(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        prefixes.must_have_no_effect()?;
        if instruction & 0x8080 != 0x8000 {
            return Err(Unknown);
        }
        let value = self.control.read(instruction >> 8 & 0x7F);
        self.write_single(Vector::new(instruction, Size::Single), value);
        Ok(())
    }

    /// `vmtvc`.
    pub(super) fn move_to_control(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        prefixes.must_have_no_effect()?;
        let number = instruction & 0x7F;
        // We do not know if `vmtvc` clears the prefix that it writes.
        if instruction & 0x8080 != 0x0080 || number <= number::PREFIX_D {
            return Err(Unknown);
        }
        let source = Vector::new(instruction >> 8, Size::Single);
        self.control.write(number, self.read(source)[0])
    }

    fn write_single(&mut self, register: Vector, value: u32) {
        self.write(register, [Some(value), None, None, None]);
    }
}
