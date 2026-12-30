//! The Allegrex CPU. See docs/hardware/cpu.md.

mod bits;
mod branch;
mod code_page;
mod control;
mod cop0;
mod data;
mod decode;
mod fast;
mod fast_coprocessor;
mod fast_parts;
mod floating_point;
mod immediate;
mod instruction;
mod multiply;
mod names;
mod open;
mod registers;
mod saved_state;
mod segment;
mod special;
mod stop;
mod system;
mod translated;
mod vector;
mod video;
mod video_unit;

pub use decode::{Decoded, Operation};
pub use instruction::Instruction;
pub use stop::{Exception, Stop, StopCause};
pub use translated::{Guest, Mode, Registers, Stored, Translator, load, store};

use crate::{access::Access, address::VirtAddr, fpu::Fpu, processor::Processor, vfpu::Vfpu};
use control::Control;
use cop0::Cop0;
pub(crate) use fast::FastMemory;
use names::opcode;
pub(crate) use open::OpenCpu;
use stop::Trap;
pub use video_unit::VideoUnit;

const RESET_VECTOR: VirtAddr = VirtAddr(0xBFC0_0000);

pub struct Cpu {
    processor: Processor,
    registers: Registers,
    pc: VirtAddr,
    /// What the last instruction decided about the instruction at `pc`.
    slot: Control,
    /// `ll` sets it, and `sc` needs it.
    linked: bool,
    /// `halt` sets it, and an interrupt clears it.
    halted: bool,
    cop0: Cop0,
    fpu: Fpu,
    /// Only the main CPU has it.
    pub vfpu: Vfpu,
    /// Only the Media Engine uses it.
    pub video_unit: VideoUnit,
    /// Only the main CPU can have it. See docs/jit.md
    translator: Option<Box<dyn Translator>>,
}

impl Cpu {
    pub fn new(processor: Processor) -> Self {
        Self {
            processor,
            registers: Registers::default(),
            pc: RESET_VECTOR,
            slot: Control::Next,
            linked: false,
            halted: false,
            cop0: Cop0::new(processor.id()),
            fpu: Fpu::new(),
            vfpu: Vfpu::new(),
            video_unit: VideoUnit::default(),
            translator: None,
        }
    }

    /// The registers keep their values. See docs/hardware/cpu.md#reset
    pub fn reset(&mut self) {
        self.cop0.reset(self.pc, self.is_in_slot());
        self.linked = false;
        self.halted = false;
        self.set_pc(RESET_VECTOR);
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
    pub fn set_interrupt(&mut self, is_active: bool) {
        self.cop0.controller_signal = is_active;
    }

    pub(crate) fn is_halted(&self) -> bool {
        self.halted
    }

    /// How many instructions only count, if the signal of the interrupt controller stays `signal`.
    pub(crate) fn idle_instructions(&self, signal: bool) -> u32 {
        let has_signal = self.cop0.controller_signal == signal;
        if self.halted && has_signal && !self.cop0.has_interrupt() {
            self.cop0.instructions_before_timer()
        } else {
            0
        }
    }

    /// The same as this number of idle instructions.
    pub(crate) fn skip_idle(&mut self, instructions: u32) {
        self.cop0.skip(instructions);
    }

    /// Runs one instruction or starts an interrupt. This takes one cycle.
    pub fn step(&mut self, bus: &mut impl Access) -> Result<(), Stop> {
        let result = self.interrupt_or_run(bus);
        self.cop0.advance();
        match result {
            Ok(()) => Ok(()),
            Err(Trap::Exception(exception)) => self.enter(exception),
            Err(Trap::Stop(cause)) => Err(self.stop(cause)),
        }
    }

    fn interrupt_or_run(&mut self, bus: &mut impl Access) -> Result<(), Trap> {
        if self.cop0.has_interrupt() {
            self.halted = false;
            if self.cop0.accepts_interrupts() {
                return Err(Exception::Interrupt.into());
            }
        }
        if !self.halted {
            let next = self.run_instruction(bus)?;
            self.continue_with(next);
        }
        Ok(())
    }

    fn enter(&mut self, exception: Exception) -> Result<(), Stop> {
        match self.cop0.enter(exception, self.pc, self.is_in_slot()) {
            Some(handler) => {
                self.set_pc(handler);
                Ok(())
            }
            None => Err(self.stop(StopCause::Exception(exception))),
        }
    }

    fn is_in_slot(&self) -> bool {
        self.slot != Control::Next
    }

    pub(crate) fn stop(&self, cause: StopCause) -> Stop {
        Stop {
            processor: self.processor,
            pc: self.pc,
            cause,
        }
    }

    fn run_instruction(&mut self, bus: &mut impl Access) -> Result<Control, Trap> {
        let instruction = Instruction(bus.read32(self.load_address(self.pc, 4)?)?);
        if self.slot == Control::Skip {
            return Ok(self.skip(instruction));
        }
        self.execute(instruction, bus)
    }

    fn execute(
        &mut self,
        instruction: Instruction,
        bus: &mut impl Access,
    ) -> Result<Control, Trap> {
        match instruction.opcode() {
            opcode::SPECIAL => self.special(instruction),
            opcode::COMPARE_ZERO => self.compare_zero(instruction),
            opcode::J..=opcode::BGTZ | opcode::BEQL..=opcode::BGTZL => Ok(self.branch(instruction)),
            opcode::ADDI..=opcode::LUI => self.immediate(instruction),
            opcode::COP0 => self.system(instruction),
            opcode::SPECIAL2 => self.special2(instruction),
            opcode::SPECIAL3 => self.special3(instruction),
            opcode::MFVME | opcode::MTVME => self.video(instruction, bus),
            opcode::LB..=opcode::SWR | opcode::LL | opcode::SC => {
                self.access_data(instruction, bus)
            }
            opcode::CACHE => self.cache(instruction),
            opcode::COP1 | opcode::LWC1 | opcode::SWC1 => self.floating_point(instruction, bus),
            opcode::COP2
            | opcode::VFPU0
            | opcode::VFPU1
            | opcode::VFPU3
            | opcode::LV_S
            | opcode::VFPU4..=opcode::VFPU5
            | opcode::SV_S
            | opcode::VFPU6..=opcode::VFPU7 => self.vector(instruction, bus),
            _ => Err(Trap::unknown(instruction)),
        }
    }

    fn rs(&self, instruction: Instruction) -> u32 {
        self.registers.get(instruction.rs())
    }

    fn rt(&self, instruction: Instruction) -> u32 {
        self.registers.get(instruction.rt())
    }
}
