//! The interface for machine code. `crates/jit` makes and runs it. See docs/jit.md

use super::{
    Cpu, code_page::CodePage, control::Control, fast::physical, floating_point::FPU, registers,
    vector::VFPU,
};
use crate::{address::VirtAddr, fpu::Fpu, memory::Memory, vfpu::Vfpu};
pub use registers::Registers;

/// What machine code must know about the CPU. Only `Cpu::step` can change it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    pub is_kernel: bool,
    pub has_fpu: bool,
    pub has_vfpu: bool,
}

/// The parts of the machine that machine code uses.
pub struct Guest<'a> {
    pub registers: &'a mut Registers,
    pub fpu: &'a mut Fpu,
    pub vfpu: &'a mut Vfpu,
    pub memory: &'a mut Memory,
    pub pc: VirtAddr,
    pub mode: Mode,
    /// The largest number of instructions.
    pub limit: u32,
}

/// Runs a part of the code of the main CPU as machine code.
pub trait Translator {
    /// Runs complete blocks from `guest.pc`, and changes it to the next instruction. The result is
    /// the number of instructions, which is 0 if there is no machine code. The CPU is never in a
    /// delay slot before or after this.
    fn run(&mut self, guest: &mut Guest<'_>) -> u32;
}

/// The result of a store on the fast path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Stored {
    /// Nothing changed, and `Cpu::step` must do the instruction.
    Refused,
    Done,
    /// The store changed an instruction that has machine code.
    ChangedCode,
}

/// The same access as on the fast path of the interpreter. The value has no sign.
pub fn load(memory: &Memory, at: VirtAddr, size: u32, is_kernel: bool) -> Option<u32> {
    let at = physical(at, size, is_kernel)?;
    match size {
        1 => memory.load(at).map(|bytes| u8::from_le_bytes(bytes).into()),
        2 => memory
            .load(at)
            .map(|bytes| u16::from_le_bytes(bytes).into()),
        _ => memory.load(at).map(u32::from_le_bytes),
    }
}

/// The same access as on the fast path of the interpreter.
pub fn store(memory: &mut Memory, at: VirtAddr, value: u32, size: u32, is_kernel: bool) -> Stored {
    let Some(at) = physical(at, size, is_kernel) else {
        return Stored::Refused;
    };
    let result = match size {
        1 => memory.store(at, [value as u8]),
        2 => memory.store(at, (value as u16).to_le_bytes()),
        _ => memory.store(at, value.to_le_bytes()),
    };
    if !matches!(result, Some(Ok(()))) {
        Stored::Refused
    } else if memory.has_removed_code() {
        Stored::ChangedCode
    } else {
        Stored::Done
    }
}

impl Cpu {
    /// Only the main CPU can use it, because the other memories have no decoded code.
    pub fn set_translator(&mut self, translator: Box<dyn Translator>) {
        self.translator = Some(translator);
    }

    pub(crate) fn take_translator(&mut self) -> Option<Box<dyn Translator>> {
        self.translator.take()
    }

    #[inline]
    pub fn has_translator(&self) -> bool {
        self.translator.is_some()
    }

    /// The same result as `run_fast`.
    pub(crate) fn run_translated(&mut self, memory: &mut Memory, limit: u32) -> u32 {
        let Some(mut translator) = self.translator.take() else {
            return self.run_fast(memory, limit);
        };
        let limit = limit.min(self.fast_limit());
        let mode = self.mode();
        let mut done = 0;
        while done < limit {
            if self.slot == Control::Next {
                done += self.run_blocks(translator.as_mut(), memory, mode, limit - done);
            }
            let interpreted = self.run_to_block(memory, mode.is_kernel, limit - done);
            if interpreted == 0 {
                break;
            }
            done += interpreted;
        }
        self.cop0.skip(done);
        self.translator = Some(translator);
        done
    }

    fn run_blocks(
        &mut self,
        translator: &mut dyn Translator,
        memory: &mut Memory,
        mode: Mode,
        limit: u32,
    ) -> u32 {
        let mut guest = Guest {
            registers: &mut self.registers,
            fpu: &mut self.fpu,
            vfpu: &mut self.vfpu,
            memory,
            pc: self.pc,
            mode,
            limit,
        };
        let done = translator.run(&mut guest);
        self.pc = guest.pc;
        done
    }

    /// Interprets the instructions to the end of the next delay slot, where a block can start.
    fn run_to_block(&mut self, memory: &mut Memory, is_kernel: bool, limit: u32) -> u32 {
        let mut page = CodePage::NONE;
        for done in 0..limit {
            let was_in_slot = self.slot != Control::Next;
            let Some(next) = self.run_next(memory, is_kernel, &mut page) else {
                return done;
            };
            self.go_on(next);
            if was_in_slot && self.slot == Control::Next {
                return done + 1;
            }
        }
        limit
    }

    fn mode(&self) -> Mode {
        Mode {
            is_kernel: self.cop0.is_kernel(),
            has_fpu: self.cop0.is_coprocessor_on(FPU),
            has_vfpu: self.processor.has_vfpu() && self.cop0.is_coprocessor_on(VFPU),
        }
    }
}
