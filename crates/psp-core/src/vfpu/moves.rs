//! The moves and the prefix instructions. See docs/hardware/vfpu.md#moves.

use super::{
    Action, Unknown, Vfpu,
    control::number,
    register::{Matrix, Size, Vector},
};

/// Bits 21 to 25 of the moves from and to the CPU registers.
const FROM_VFPU: u32 = 3;
const TO_VFPU: u32 = 7;
const CONTROL: u32 = 1 << 7;

/// Bits 16 to 25 of the vector instructions.
const VMOV: u32 = 0x000;
const VMFVC: u32 = 0x050;
const VMTVC: u32 = 0x051;
/// Bits 16 to 25 of the matrix instructions.
const VMMOV: u32 = 0x380;

impl Vfpu {
    /// `mfv`, `mtv`, `mfvc` and `mtvc`.
    pub(super) fn move_cpu_register(
        &mut self,
        instruction: u32,
        rt: u32,
    ) -> Result<Action, Unknown> {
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

    /// `vpfxs`, `vpfxt` and `vpfxd`.
    pub(super) fn set_prefix(&mut self, instruction: u32) -> Result<(), Unknown> {
        let number = match instruction >> 24 & 3 {
            0 => number::PREFIX_S,
            1 => number::PREFIX_T,
            2 => number::PREFIX_D,
            _ => return Err(Unknown),
        };
        self.control.write(number, instruction & 0x00FF_FFFF)
    }

    /// `vmov`, `vmfvc` and `vmtvc`.
    pub(super) fn move_vector(&mut self, instruction: u32) -> Result<(), Unknown> {
        let prefixes = std::mem::take(&mut self.control.prefixes);
        match instruction >> 16 & 0x3FF {
            VMOV => {
                let size = Size::of(instruction);
                let source = self.read(Vector::new(instruction >> 8, size));
                let result = prefixes.d.apply(prefixes.s.apply(source, size)?);
                self.write(Vector::new(instruction, size), result);
                Ok(())
            }
            VMFVC if instruction & 0x8080 == 0x8000 => {
                prefixes.must_have_no_effect()?;
                let value = self.control.read(instruction >> 8 & 0x7F);
                self.write_single(Vector::new(instruction, Size::Single), value);
                Ok(())
            }
            VMTVC if instruction & 0x8080 == 0x0080 => {
                prefixes.must_have_no_effect()?;
                self.write_control_from_vector(instruction)
            }
            _ => Err(Unknown),
        }
    }

    fn write_control_from_vector(&mut self, instruction: u32) -> Result<(), Unknown> {
        let number = instruction & 0x7F;
        // We do not know if `vmtvc` clears the prefix that it writes.
        if number <= number::PREFIX_D {
            return Err(Unknown);
        }
        let source = Vector::new(instruction >> 8, Size::Single);
        self.control.write(number, self.read(source)[0])
    }

    /// `vmmov`.
    pub(super) fn move_matrix(&mut self, instruction: u32) -> Result<(), Unknown> {
        let size = Size::of(instruction);
        if instruction >> 16 & 0x3FF != VMMOV || size == Size::Single {
            return Err(Unknown);
        }
        std::mem::take(&mut self.control.prefixes).must_have_no_effect()?;
        let from = Matrix::new(instruction >> 8, size);
        let to = Matrix::new(instruction, size);
        if from != to && from.shares_registers(to) {
            return Err(Unknown);
        }
        for (from, to) in from.lines().zip(to.lines()) {
            self.write(to, self.read(from).map(Some));
        }
        Ok(())
    }

    fn write_single(&mut self, register: Vector, value: u32) {
        self.write(register, [Some(value), None, None, None]);
    }
}
