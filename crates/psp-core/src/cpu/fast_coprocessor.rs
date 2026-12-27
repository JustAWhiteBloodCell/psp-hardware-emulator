//! The FPU and the VFPU for the decoded code. See docs/design.md#decoded-code
//! Each function gives nothing and changes nothing if `step` must do the instruction. An example is
//! a coprocessor that is off.

use super::{Cpu, Instruction, control::Control, floating_point::FPU, vector::VFPU};
use crate::vfpu::{Size, Vector};

impl Cpu {
    /// The calculations, the moves and the branches of the FPU.
    pub(super) fn fast_fpu(&mut self, instruction: Instruction, rt: u32) -> Option<Control> {
        self.require(FPU)?;
        let action = self.fpu.try_execute(instruction.0, rt)?;
        Some(self.complete(instruction, action))
    }

    pub(super) fn fpu_word(&self, register: usize) -> Option<[u8; 4]> {
        self.require(FPU)?;
        Some(self.fpu.register(register).to_le_bytes())
    }

    pub(super) fn set_fpu_word(&mut self, register: usize, bytes: [u8; 4]) -> Option<Control> {
        self.require(FPU)?;
        self.fpu.set_register(register, u32::from_le_bytes(bytes));
        Some(Control::Next)
    }

    /// `number` is the number of the vector in the instruction.
    pub(super) fn single(&self, number: u8) -> Option<[u8; 4]> {
        self.require_vfpu()?;
        Some(self.vfpu.read(vector(number, Size::Single))[0].to_le_bytes())
    }

    pub(super) fn set_single(&mut self, number: u8, bytes: [u8; 4]) -> Option<Control> {
        self.require_vfpu()?;
        let values = [Some(u32::from_le_bytes(bytes)), None, None, None];
        self.vfpu.write(vector(number, Size::Single), values);
        Some(Control::Next)
    }

    pub(super) fn quad(&self, number: u8) -> Option<[u8; 16]> {
        self.require_vfpu()?;
        let words = self.vfpu.read(vector(number, Size::Quad));
        let mut bytes = [0; 16];
        bytes.copy_from_slice(words.map(u32::to_le_bytes).as_flattened());
        Some(bytes)
    }

    pub(super) fn set_quad(&mut self, number: u8, bytes: [u8; 16]) -> Option<Control> {
        self.require_vfpu()?;
        let words = bytes.as_chunks().0;
        let values = std::array::from_fn(|lane| Some(u32::from_le_bytes(words[lane])));
        self.vfpu.write(vector(number, Size::Quad), values);
        Some(Control::Next)
    }

    /// The calculations, the moves, the prefixes and the branches of the VFPU.
    pub(super) fn fast_vfpu(&mut self, instruction: Instruction, rt: u32) -> Option<Control> {
        self.require_vfpu()?;
        let action = self.vfpu.try_execute(instruction.0, rt)?;
        Some(self.complete(instruction, action))
    }

    fn require_vfpu(&self) -> Option<()> {
        if self.processor.has_vfpu() {
            self.require(VFPU)
        } else {
            None
        }
    }

    fn require(&self, coprocessor: u32) -> Option<()> {
        self.cop0.is_coprocessor_on(coprocessor).then_some(())
    }
}

fn vector(number: u8, size: Size) -> Vector {
    Vector::new(number.into(), size)
}
