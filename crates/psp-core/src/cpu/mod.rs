//! The Allegrex CPU. See docs/hardware/cpu.md.

mod bits;
mod branch;
mod control;
mod data;
mod immediate;
mod instruction;
mod multiply;
mod names;
mod registers;
mod segment;
mod special;
mod stop;

pub use instruction::Instruction;
pub use stop::{Exception, Stop, StopCause};

use crate::{
    address::{PhysAddr, VirtAddr},
    bus::Bus,
};
use control::Control;
use names::opcode;
use registers::Registers;
use stop::Trap;

const RESET_VECTOR: VirtAddr = VirtAddr(0xBFC0_0000);

pub struct Cpu {
    registers: Registers,
    pc: VirtAddr,
    /// What the last instruction decided about the instruction at `pc`.
    slot: Control,
    /// `ll` sets it, and `sc` needs it.
    linked: bool,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            registers: Registers::default(),
            pc: RESET_VECTOR,
            slot: Control::Next,
            linked: false,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn pc(&self) -> VirtAddr {
        self.pc
    }

    /// Continues at a different address, and forgets a branch that is not complete.
    pub fn set_pc(&mut self, pc: VirtAddr) {
        self.pc = pc;
        self.slot = Control::Next;
    }

    pub fn register(&self, number: usize) -> u32 {
        self.registers.get(number)
    }

    pub fn set_register(&mut self, number: usize, value: u32) {
        self.registers.set(number, value);
    }

    /// The signal from the interrupt controller. It stays until the next call.
    pub fn set_interrupt(&mut self, _is_active: bool) {}

    /// Runs one instruction.
    pub fn step(&mut self, bus: &mut Bus) -> Result<(), Stop> {
        match self.run_instruction(bus) {
            Ok(next) => {
                self.continue_with(next);
                Ok(())
            }
            Err(trap) => Err(Stop {
                pc: self.pc,
                cause: trap.into(),
            }),
        }
    }

    fn run_instruction(&mut self, bus: &mut Bus) -> Result<Control, Trap> {
        let instruction = Instruction(bus.read32(self.translate(self.pc)?)?);
        if self.slot == Control::Skip {
            return Ok(self.skip(instruction));
        }
        self.execute(instruction, bus)
    }

    fn execute(&mut self, instruction: Instruction, bus: &mut Bus) -> Result<Control, Trap> {
        match instruction.opcode() {
            opcode::SPECIAL => self.special(instruction),
            opcode::COMPARE_ZERO => self.compare_zero(instruction),
            opcode::J..=opcode::BGTZ | opcode::BEQL..=opcode::BGTZL => self.branch(instruction),
            opcode::ADDI..=opcode::LUI => self.immediate(instruction),
            opcode::SPECIAL3 => self.special3(instruction),
            opcode::LB..=opcode::SWR | opcode::LL | opcode::SC => {
                self.access_data(instruction, bus)
            }
            _ => Err(Trap::unknown(instruction)),
        }
    }

    fn translate(&self, at: VirtAddr) -> Result<PhysAddr, Trap> {
        segment::translate(at).ok_or(Trap::Stop(StopCause::Segment(at)))
    }

    fn rs(&self, instruction: Instruction) -> u32 {
        self.registers.get(instruction.rs())
    }

    fn rt(&self, instruction: Instruction) -> u32 {
        self.registers.get(instruction.rt())
    }
}
