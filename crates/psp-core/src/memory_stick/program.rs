//! Runs small programs that send many packets. See docs/hardware/memory-stick.md#program-unit.

mod execution;
mod instruction;
mod saved_state;

use super::{interface::Interface, link::Link, packet::Packet, transfer::Transfer, unsupported};
use crate::fault::Fault;
use execution::Next;

const MEMORY_WORDS: usize = 128;
const LAST_ADDRESS: u32 = MEMORY_WORDS as u32 - 1;
type Memory = [u16; MEMORY_WORDS];

/// The bits of the control register.
const RUN: u32 = 1 << 0;
const HAS_INTERRUPT: u32 = 1 << 2;
const CLEAR_INTERRUPT: u32 = 1 << 3;
/// The driver writes these bits, but we do not know their function.
const UNKNOWN_MODE: u32 = 0xF0;

enum Phase {
    Idle,
    /// A packet does not have all its bytes from port A yet.
    PortA(Packet),
    /// A packet moves its data through port B.
    PortB(Transfer),
}

pub(super) struct ProgramUnit {
    memory: Memory,
    /// The next word for the driver or for the program. It is `MEMORY_WORDS` after the last one.
    position: u32,
    unknown_mode: u32,
    phase: Phase,
    result: u32,
    has_interrupt: bool,
    counters: [u16; 3],
    port_a: Vec<u8>,
    /// The byte of the last packet, before a program waits for it.
    received: u8,
    /// The byte of a packet is in bits 8 to 15, and the INT is in bits 0 to 3.
    compare_value: u16,
    is_equal: bool,
}

impl Default for ProgramUnit {
    fn default() -> Self {
        Self {
            memory: [0; MEMORY_WORDS],
            position: 0,
            unknown_mode: 0,
            phase: Phase::Idle,
            result: 0,
            has_interrupt: false,
            counters: [0; 3],
            port_a: Vec::new(),
            received: 0,
            compare_value: 0,
            is_equal: false,
        }
    }
}

/// The registers.
impl ProgramUnit {
    pub(super) fn control(&self) -> u32 {
        let run = if self.is_running() { RUN } else { 0 };
        let interrupt = if self.has_interrupt { HAS_INTERRUPT } else { 0 };
        self.unknown_mode | run | interrupt
    }

    /// A write of the run bit starts a program, if none runs.
    pub(super) fn write_control(
        &mut self,
        value: u32,
        interface: &mut Interface,
        link: Link<'_>,
    ) -> Result<(), Fault> {
        let unknown = value & !(RUN | HAS_INTERRUPT | CLEAR_INTERRUPT | UNKNOWN_MODE);
        if unknown != 0 {
            return Err(unsupported("the program control bits", unknown));
        }
        if self.is_running() && value & RUN == 0 {
            return Err(unsupported("the stop of a program", value));
        }
        self.unknown_mode = value & UNKNOWN_MODE;
        if value & CLEAR_INTERRUPT != 0 {
            self.has_interrupt = false;
        }
        if self.is_running() || value & RUN == 0 {
            return Ok(());
        }
        if interface.is_busy() {
            return Err(unsupported("a program during a packet", value));
        }
        self.result = 0;
        self.run(Next::Instruction, interface, link)
    }

    pub(super) fn is_running(&self) -> bool {
        match self.phase {
            Phase::Idle => false,
            Phase::PortA(_) | Phase::PortB(_) => true,
        }
    }

    /// Port B can move a word.
    pub(super) fn requests_dma(&self) -> bool {
        match self.phase {
            Phase::Idle | Phase::PortA(_) => false,
            Phase::PortB(_) => true,
        }
    }

    pub(super) fn has_interrupt(&self) -> bool {
        self.has_interrupt
    }

    pub(super) fn result(&self) -> u32 {
        self.result
    }

    pub(super) fn address(&self) -> u32 {
        self.position & LAST_ADDRESS
    }

    pub(super) fn set_address(&mut self, value: u32) -> Result<(), Fault> {
        self.check_idle(value)?;
        if value > LAST_ADDRESS {
            return Err(unsupported("the program address", value));
        }
        self.position = value;
        Ok(())
    }

    /// The address increases, and it continues at 0 after the last word.
    pub(super) fn write_word(&mut self, value: u32) -> Result<(), Fault> {
        self.check_idle(value)?;
        let address = self.address();
        self.memory[address as usize] = value as u16;
        self.position = (address + 1) & LAST_ADDRESS;
        Ok(())
    }

    pub(super) fn counter(&self, index: usize) -> u32 {
        self.counters[index].into()
    }

    pub(super) fn set_counter(&mut self, index: usize, value: u32) -> Result<(), Fault> {
        self.check_idle(value)?;
        self.counters[index] = value as u16;
        Ok(())
    }

    fn check_idle(&self, value: u32) -> Result<(), Fault> {
        if self.is_running() {
            Err(unsupported("a register write during a program", value))
        } else {
            Ok(())
        }
    }
}
