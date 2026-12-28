//! Reads the commands of a list. See docs/hardware/graphics-engine.md#lists.

use super::{
    command::{self, Command},
    copy,
    drawing::Drawing,
    state::State,
    unsupported,
    vertices::Addresses,
};
use crate::{
    address::PhysAddr,
    fault::Fault,
    memory::Memory,
    saved_state::{Section, StateError, Value},
};

const RUNNING: u32 = 1 << 0;
const NO_JUMP: u32 = 1 << 1;
const DEPTH_1: u32 = 1 << 8;
const DEPTH_2: u32 = 1 << 9;

/// All commands that the main memory can contain. A longer list has a loop.
const LONGEST_LIST: u32 = (32 << 20) / 4;
const ADDRESS_BITS: u32 = 0x0FFF_FFFF;

pub const SIGNAL_CAUSE: u32 = 1 << 0;
pub const END_CAUSE: u32 = 1 << 1;
pub const FINISH_CAUSE: u32 = 1 << 2;

/// Where a call continues, and its offset.
#[derive(Clone, Copy, Default)]
pub struct Caller {
    pub address: u32,
    pub offset: u32,
}

#[derive(Default)]
pub struct List {
    pub address: u32,
    pub stall: u32,
    pub callers: [Caller; 2],
    pub addresses: Addresses,
    pub offset: u32,
    depth: usize,
    is_running: bool,
    skips_jump: bool,
}

impl List {
    pub fn control(&self) -> u32 {
        let flag = |is_set: bool, bit| if is_set { bit } else { 0 };
        flag(self.is_running, RUNNING)
            | flag(self.skips_jump, NO_JUMP)
            | [0, DEPTH_1, DEPTH_2][self.depth]
    }

    pub fn set_control(&mut self, value: u32) -> Result<(), Fault> {
        self.depth = match value & !(RUNNING | NO_JUMP) {
            0 => 0,
            DEPTH_1 => 1,
            DEPTH_2 => 2,
            _ => return Err(unsupported("the run value", value)),
        };
        self.is_running = value & RUNNING != 0;
        self.skips_jump = value & NO_JUMP != 0;
        Ok(())
    }

    /// After `run`, a running list waits at the stall address.
    pub fn is_running(&self) -> bool {
        self.is_running
    }

    pub fn stop(&mut self) {
        self.is_running = false;
    }

    /// Runs to the end or to the stall address. Returns the causes of an interrupt.
    pub fn run(
        &mut self,
        state: &mut State,
        drawing: &mut Drawing,
        memory: &mut Memory,
    ) -> Result<u32, Fault> {
        let mut causes = 0;
        for _ in 0..LONGEST_LIST {
            if !self.is_running || self.address == self.stall {
                return Ok(causes);
            }
            let at = u64::from(self.address);
            drawing.pixels.show(&(at..at + 4), memory)?;
            let word = memory.read(PhysAddr(self.address))?;
            causes |= self.execute(Command(u32::from_le_bytes(word)), state, drawing, memory)?;
        }
        Err(unsupported("a list without an end at", self.address))
    }

    fn execute(
        &mut self,
        command: Command,
        state: &mut State,
        drawing: &mut Drawing,
        memory: &mut Memory,
    ) -> Result<u32, Fault> {
        let has_new_state = state.set(command);
        let argument = command.argument();
        let mut next = self.address.wrapping_add(4);
        let mut causes = 0;
        match command.number() {
            command::NOP | command::SECOND_NOP | command::BASE => {}
            command::VERTEX_ADDRESS => self.addresses.vertices = self.resolve(argument, state),
            command::INDEX_ADDRESS => self.addresses.indices = self.resolve(argument, state),
            command::OFFSET => self.offset = argument << 8,
            command::ORIGIN => self.offset = self.address,
            command::JUMP => next = self.target(argument, state),
            command::CONDITIONAL_JUMP => {
                if !std::mem::take(&mut self.skips_jump) {
                    next = self.target(argument, state);
                }
            }
            command::CALL => {
                self.call(command, next)?;
                next = self.target(argument, state);
            }
            command::RETURN => next = self.return_to_caller(command)?,
            command::SIGNAL => causes = SIGNAL_CAUSE,
            command::FINISH => causes = FINISH_CAUSE,
            command::END => {
                causes = END_CAUSE;
                self.is_running = false;
                drawing.end_shape();
            }
            _ if command.is_state() => {
                if has_new_state {
                    drawing.set_new_state();
                }
            }
            _ if state.set_matrix(command)? => drawing.set_new_state(),
            _ => self.work(command, state, drawing, memory)?,
        }
        self.address = next;
        Ok(causes)
    }

    /// The commands that read or write more than the state.
    fn work(
        &mut self,
        command: Command,
        state: &mut State,
        drawing: &mut Drawing,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        match command.number() {
            command::DRAW_PRIMITIVE | command::LOAD_PALETTE if command.count() == 0 => {}
            command::TEST_BOX if command.count() == 0 => self.skips_jump = false,
            command::DRAW_PRIMITIVE => {
                drawing.draw(command, &mut self.addresses, state, memory)?;
            }
            command::DRAW_BEZIER | command::DRAW_SPLINE => {
                drawing.draw_surface(command, &mut self.addresses, state, memory)?;
            }
            command::DRAW_VERTEX => {
                drawing.draw_single_vertex(command, state, memory)?;
            }
            command::START_COPY => {
                drawing.set_new_state();
                let copy = state.copy();
                let width = memory.width();
                let areas = copy::areas(command, &copy);
                for area in areas.iter().flat_map(|area| width.areas(area)) {
                    drawing.pixels.show(&area, memory)?;
                }
                copy::run(command, &copy, memory)?;
            }
            command::LOAD_PALETTE => {
                drawing.set_new_state();
                drawing.load_palette(command.count(), state, memory)?;
            }
            _ => return Err(refuse(command)),
        }
        Ok(())
    }

    fn resolve(&self, argument: u32, state: &State) -> u32 {
        let high = state.bits(command::BASE, 16, 4) << 24;
        self.offset.wrapping_add(high | argument) & ADDRESS_BITS
    }

    fn target(&self, argument: u32, state: &State) -> u32 {
        self.resolve(argument & !3, state)
    }

    fn call(&mut self, command: Command, address: u32) -> Result<(), Fault> {
        let caller = self
            .callers
            .get_mut(self.depth)
            .ok_or_else(|| unsupported("a third nested call", command.0))?;
        *caller = Caller {
            address,
            offset: self.offset,
        };
        self.depth += 1;
        Ok(())
    }

    fn return_to_caller(&mut self, command: Command) -> Result<u32, Fault> {
        let depth = self
            .depth
            .checked_sub(1)
            .ok_or_else(|| unsupported("a return without a call", command.0))?;
        self.depth = depth;
        self.offset = self.callers[depth].offset;
        Ok(self.callers[depth].address)
    }
}

fn refuse(command: Command) -> Fault {
    let what = match command.number() {
        command::TEST_BOX => "the box command",
        _ => "the unknown command",
    };
    unsupported(what, command.0)
}

impl Value for List {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            address,
            stall,
            callers,
            addresses,
            offset,
            depth,
            is_running,
            skips_jump,
        } = self;
        section.value(address)?;
        section.value(stall)?;
        section.value(callers)?;
        section.value(addresses)?;
        section.value(offset)?;
        let mut calls = *depth as u32;
        section.value(&mut calls)?;
        section.check(
            calls as usize <= callers.len(),
            "the number of nested calls",
        )?;
        *depth = calls as usize;
        section.value(is_running)?;
        section.value(skips_jump)
    }
}

impl Value for Caller {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { address, offset } = self;
        section.value(address)?;
        section.value(offset)
    }
}
