//! The serial port between the CPU and syscon. See docs/hardware/syscon.md#serial-port.

use super::{KeptState, Power, Syscon, chip::Connections};
use crate::{
    ata_drive::AtaDrive,
    buttons::{Buttons, Stick},
    device::Device,
    fault::Fault,
    memory::Memory,
    memory_stick::MemoryStick,
    saved_state::{SectionId, StateError, StateFile},
    warning::Warning,
};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};

pub(crate) const DEVICE: &str = "syscon port";
const CONTROL_0: u32 = 0x00;
const CONTROL_1: u32 = 0x04;
const DATA: u32 = 0x08;
const STATUS: u32 = 0x0C;
const INTERRUPT_ENABLE: u32 = 0x14;
const RAW_INTERRUPTS: u32 = 0x18;
const INTERRUPT_CLEAR: u32 = 0x20;
const DMA_CONTROL: u32 = 0x24;

/// 16-bit words, with syscon as the master of the clock.
const SYSCON_MODE: u32 = 0xCF;
const SLAVE: u32 = 1 << 2;
const ON: u32 = 1 << 1;

const TRANSMIT_EMPTY: u32 = 1;
const TRANSMIT_HAS_SPACE: u32 = 1 << 1;
const RECEIVE_HAS_DATA: u32 = 1 << 2;
const RECEIVE_FULL: u32 = 1 << 3;

const OVERRUN: u32 = 1;
const TIMEOUT: u32 = 1 << 1;
const RECEIVE_HALF_FULL: u32 = 1 << 2;
const TRANSMIT_HALF_EMPTY: u32 = 1 << 3;

const QUEUE_WORDS: usize = 8;

pub struct Port {
    chip: Syscon,
    pub(crate) connections: Connections,
    control_0: u32,
    control_1: u32,
    transmit: VecDeque<u16>,
    receive: VecDeque<u16>,
    overrun: bool,
    write_count: u64,
    /// See docs/hardware/syscon.md#service-mode
    pub(crate) has_service_mode: bool,
}

impl Port {
    pub(crate) fn new(chip: Syscon) -> Self {
        Self {
            chip,
            connections: Connections::default(),
            control_0: 0,
            control_1: 0,
            transmit: VecDeque::new(),
            receive: VecDeque::new(),
            overrun: false,
            write_count: 0,
            has_service_mode: false,
        }
    }

    /// The firmware gets the buttons with its next command.
    pub fn set_buttons(&mut self, buttons: Buttons) {
        self.connections.set_buttons(buttons);
    }

    /// The firmware gets the position with its next command.
    pub fn set_stick(&mut self, stick: Stick) {
        self.connections.stick = stick;
    }

    /// Syscon controls the power of the stick, and it sees if there is one.
    pub fn connect_memory_stick(&mut self, controller: Rc<RefCell<MemoryStick>>) {
        self.connections.memory_stick = controller;
    }

    /// Syscon controls the power and the reset of the drive.
    pub(crate) fn connect_umd_drive(&mut self, drive: Rc<RefCell<AtaDrive>>) {
        self.connections.umd_drive = drive;
    }

    /// Syscon keeps its data in a sleep. It also stops the power of the drive.
    pub(crate) fn lose_power(&mut self) {
        if self.power() == Power::Off {
            self.keep_only_the_kept_state();
        }
        self.connections.umd_has_power = false;
    }

    /// The port is a part of the main chip, and syscon is not.
    pub(crate) fn reset(&mut self) {
        let Self {
            chip: _,
            connections: _,
            control_0,
            control_1,
            transmit,
            receive,
            overrun,
            // Only the program uses it.
            write_count: _,
            has_service_mode: _,
        } = self;
        *control_0 = 0;
        *control_1 = 0;
        transmit.clear();
        receive.clear();
        *overrun = false;
    }

    /// Thus the next start in this run is equal to a start in the next run.
    fn keep_only_the_kept_state(&mut self) {
        let state = self.kept_state();
        self.chip.forget();
        self.connections.forget();
        self.restore(&state);
    }

    pub(crate) fn power(&self) -> Power {
        self.connections.power()
    }

    pub(crate) fn stops_main_chip(&self) -> bool {
        self.connections.stops_main_chip()
    }

    pub(crate) fn take_reset(&mut self) -> bool {
        self.connections.take_reset()
    }

    /// The bus does not operate during a sleep, but the clock does.
    pub(crate) fn advance_clock(&mut self, cycles: u32) {
        self.connections.clock.advance(cycles);
    }

    /// The data that syscon keeps while the console is off.
    pub fn kept_state(&self) -> KeptState {
        self.connections.clock.kept_state(self.chip.scratchpad)
    }

    /// Counts the commands that change this data. The clock that runs is not such a change.
    pub fn write_count(&self) -> u64 {
        self.write_count
    }

    pub fn restore(&mut self, state: &KeptState) {
        self.connections.clock.restore(state);
        self.chip.scratchpad = state.scratchpad;
    }

    /// The CPU asks syscon to do the command in the transmit queue.
    pub(crate) fn request(&mut self) -> Result<(), Fault> {
        if self.control_1 != SLAVE | ON {
            return Err(unsupported("a request with control value", self.control_1));
        }
        let request: Vec<u8> = self.transmit.drain(..).flat_map(u16::to_be_bytes).collect();
        let kept = self.kept_state();
        let answer = self.chip.exchange(&request, &mut self.connections)?;
        if self.kept_state() != kept {
            self.write_count += 1;
        }
        for &pair in answer.as_chunks().0 {
            self.accept(u16::from_be_bytes(pair));
        }
        Ok(())
    }

    fn accept(&mut self, word: u16) {
        if self.receive.len() < QUEUE_WORDS {
            self.receive.push_back(word);
        } else {
            self.overrun = true;
        }
    }

    fn send(&mut self, value: u32) -> Result<(), Fault> {
        if self.transmit.len() == QUEUE_WORDS {
            return Err(unsupported("data for a full queue:", value));
        }
        self.transmit.push_back(value as u16);
        Ok(())
    }

    fn status(&self) -> u32 {
        flag(self.transmit.is_empty(), TRANSMIT_EMPTY)
            | flag(self.transmit.len() < QUEUE_WORDS, TRANSMIT_HAS_SPACE)
            | flag(!self.receive.is_empty(), RECEIVE_HAS_DATA)
            | flag(self.receive.len() == QUEUE_WORDS, RECEIVE_FULL)
    }

    fn raw_interrupts(&self) -> u32 {
        flag(self.overrun, OVERRUN)
            | flag(self.receive.len() >= QUEUE_WORDS / 2, RECEIVE_HALF_FULL)
            | flag(self.transmit.len() <= QUEUE_WORDS / 2, TRANSMIT_HALF_EMPTY)
    }

    fn clear_interrupts(&mut self, value: u32) -> Result<(), Fault> {
        if value & !(OVERRUN | TIMEOUT) != 0 {
            return Err(unsupported("the interrupt clear value", value));
        }
        self.overrun &= value & OVERRUN == 0;
        Ok(())
    }
}

impl Device for Port {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            CONTROL_0 => Ok(self.control_0),
            CONTROL_1 => Ok(self.control_1),
            DATA => self.receive.pop_front().map(u32::from).ok_or(unsupported(
                "a read of an empty queue, status",
                self.status(),
            )),
            STATUS => Ok(self.status()),
            // We refuse all other values of these two registers.
            INTERRUPT_ENABLE | DMA_CONTROL => Ok(0),
            RAW_INTERRUPTS => Ok(self.raw_interrupts()),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            CONTROL_0 if value == SYSCON_MODE => self.control_0 = value,
            CONTROL_0 => return Err(unsupported("the control 0 value", value)),
            CONTROL_1 if value & !ON == SLAVE => self.control_1 = value,
            CONTROL_1 => return Err(unsupported("the control 1 value", value)),
            DATA => self.send(value)?,
            INTERRUPT_ENABLE if value == 0 => {}
            INTERRUPT_ENABLE => return Err(unsupported("the interrupt enable value", value)),
            INTERRUPT_CLEAR => self.clear_interrupts(value)?,
            DMA_CONTROL if value == 0 => {}
            DMA_CONTROL => return Err(unsupported("the DMA value", value)),
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }

    fn advance(&mut self, cycles: u32) {
        self.advance_clock(cycles);
    }

    fn warnings(&self) -> Vec<Warning> {
        self.connections.clock.warnings()
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 4,
        };
        let Self {
            chip,
            connections,
            control_0,
            control_1,
            transmit,
            receive,
            overrun,
            // Only the program uses it.
            write_count: _,
            // Only a test sets it.
            has_service_mode: _,
        } = self;
        file.section(id, |section| {
            section.value(chip)?;
            section.value(connections)?;
            section.value(control_0)?;
            section.value(control_1)?;
            section.queue(transmit, QUEUE_WORDS)?;
            section.queue(receive, QUEUE_WORDS)?;
            section.value(overrun)
        })
    }
}

fn flag(is_active: bool, bit: u32) -> u32 {
    if is_active { bit } else { 0 }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
