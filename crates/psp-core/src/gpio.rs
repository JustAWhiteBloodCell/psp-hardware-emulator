//! The general input and output pins. See docs/hardware/gpio.md.

use crate::{
    ata_drive::AtaDrive,
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    syscon::{self, Port},
};
use std::{cell::RefCell, rc::Rc};

const DEVICE: &str = "GPIO";
const OUTPUT_ENABLE: u32 = 0x00;
const READ: u32 = 0x04;
const SET: u32 = 0x08;
const CLEAR: u32 = 0x0C;
const LEVEL_MODE: u32 = 0x10;
const FALLING_EDGE: u32 = 0x14;
const RISING_EDGE: u32 = 0x18;
const INTERRUPT_ENABLE: u32 = 0x1C;
const INTERRUPT_STATE: u32 = 0x20;
const INTERRUPT_CLEAR: u32 = 0x24;
const INPUT_ENABLE: u32 = 0x40;
const CAPTURE_PINS: u32 = 0x30;
const CAPTURE_ENABLE: u32 = 0x34;
const CAPTURE_STATE: u32 = 0x48;

/// A pin number of 5 bits for each of the four ports.
const CAPTURE_PIN_BITS: u32 = 0x1F1F_1F1F;

const SYSCON_REQUEST: u32 = 1 << 3;
const SYSCON_READY: u32 = 1 << 4;
const UMD_ALIVE: u32 = 1 << 24;
const DISC_POWER: u32 = 1 << 25;
const DISC_PRESENT: u32 = 1 << 26;

const INTERRUPT_LINE: u64 = 1 << 4;

/// Bit N of each field is pin N.
pub struct Gpio {
    /// The signals that the board gives to the pins.
    inputs: u32,
    outputs: u32,
    output_enable: u32,
    input_enable: u32,
    falling_edge: u32,
    rising_edge: u32,
    interrupt_enable: u32,
    interrupt_state: u32,
    capture_pins: u32,
    syscon: Option<Rc<RefCell<Port>>>,
    umd_drive: Option<Rc<RefCell<AtaDrive>>>,
}

impl Gpio {
    pub fn new(inputs: u32) -> Self {
        Self {
            inputs,
            outputs: 0,
            output_enable: 0,
            input_enable: 0,
            falling_edge: 0,
            rising_edge: 0,
            interrupt_enable: 0,
            interrupt_state: 0,
            capture_pins: 0,
            syscon: None,
            umd_drive: None,
        }
    }

    /// The board changes the signals of the pins.
    pub fn set_inputs(&mut self, inputs: u32) {
        let old = self.pins();
        self.inputs = inputs;
        let new = self.pins();
        self.interrupt_state |= new & !old & self.rising_edge | old & !new & self.falling_edge;
    }

    pub fn insert_disc(&mut self) {
        self.set_inputs(self.inputs | DISC_PRESENT);
    }

    pub fn remove_disc(&mut self) {
        self.set_inputs(self.inputs & !DISC_PRESENT);
    }

    /// Syscon asks the boot ROM for the Memory Stick. See docs/hardware/syscon.md#service-mode
    pub(crate) fn select_memory_stick(&mut self) {
        self.set_inputs(self.inputs | SYSCON_READY);
    }

    pub(crate) fn connect_syscon(&mut self, port: Rc<RefCell<Port>>) {
        self.syscon = Some(port);
        self.show_umd_power();
    }

    /// Syscon keeps the power of the drive also in a reset of this chip.
    fn show_umd_power(&mut self) {
        let has_power = |port: &Rc<RefCell<Port>>| port.borrow().connections.umd_has_power;
        let umd_alive = if self.syscon.as_ref().is_some_and(has_power) {
            UMD_ALIVE
        } else {
            0
        };
        self.set_inputs(self.inputs & !UMD_ALIVE | umd_alive);
    }

    pub(crate) fn connect_umd_drive(&mut self, drive: Rc<RefCell<AtaDrive>>) {
        let has_power = self.pins() & DISC_POWER != 0;
        drive.borrow_mut().set_disc_power(has_power);
        self.umd_drive = Some(drive);
    }

    /// Syscon answers immediately. See docs/hardware/syscon.md#pins
    fn change_outputs(&mut self, outputs: u32, output_enable: u32) -> Result<(), Fault> {
        let old = self.pins();
        self.outputs = outputs;
        self.output_enable = output_enable;
        let new = self.pins();
        if let Some(drive) = &self.umd_drive {
            drive.borrow_mut().set_disc_power(new & DISC_POWER != 0);
        }
        if (old ^ new) & SYSCON_REQUEST == 0 {
            return Ok(());
        }
        let Some(port) = self.syscon.clone() else {
            return Ok(());
        };
        // The pin can be 1 before the first request. See docs/hardware/syscon.md#service-mode
        self.set_inputs(self.inputs & !SYSCON_READY);
        if new & SYSCON_REQUEST != 0 {
            port.borrow_mut().request()?;
            self.show_umd_power();
            self.set_inputs(self.inputs | SYSCON_READY);
        }
        Ok(())
    }

    fn pins(&self) -> u32 {
        let is_asleep = |drive: &Rc<RefCell<AtaDrive>>| drive.borrow().is_asleep();
        let inputs = if self.umd_drive.as_ref().is_some_and(is_asleep) {
            self.inputs & !UMD_ALIVE
        } else {
            self.inputs
        };
        self.outputs & self.output_enable | inputs & self.input_enable & !self.output_enable
    }
}

impl Device for Gpio {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            OUTPUT_ENABLE => Ok(self.output_enable),
            READ => Ok(self.pins()),
            // We refuse all other values of these registers.
            LEVEL_MODE | CAPTURE_ENABLE | CAPTURE_STATE => Ok(0),
            FALLING_EDGE => Ok(self.falling_edge),
            RISING_EDGE => Ok(self.rising_edge),
            INTERRUPT_ENABLE => Ok(self.interrupt_enable),
            INTERRUPT_STATE => Ok(self.interrupt_state),
            CAPTURE_PINS => Ok(self.capture_pins),
            INPUT_ENABLE => Ok(self.input_enable),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            OUTPUT_ENABLE => self.change_outputs(self.outputs, value)?,
            SET => self.change_outputs(self.outputs | value, self.output_enable)?,
            CLEAR => self.change_outputs(self.outputs & !value, self.output_enable)?,
            LEVEL_MODE if value == 0 => {}
            LEVEL_MODE => return Err(unsupported("the level mode for pins", value)),
            FALLING_EDGE => self.falling_edge = value,
            RISING_EDGE => self.rising_edge = value,
            INTERRUPT_ENABLE => self.interrupt_enable = value,
            INTERRUPT_CLEAR => self.interrupt_state &= !value,
            CAPTURE_PINS if value & !CAPTURE_PIN_BITS == 0 => self.capture_pins = value,
            CAPTURE_PINS => return Err(unsupported("the capture pins", value)),
            CAPTURE_ENABLE if value == 0 => {}
            CAPTURE_ENABLE => return Err(unsupported("a timer capture for ports", value)),
            INPUT_ENABLE => self.input_enable = value,
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }

    fn interrupts(&self) -> u64 {
        if self.interrupt_state & self.interrupt_enable != 0 {
            INTERRUPT_LINE
        } else {
            0
        }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            inputs,
            outputs,
            output_enable,
            input_enable,
            falling_edge,
            rising_edge,
            interrupt_enable,
            interrupt_state,
            capture_pins,
            // Syscon has its own slot.
            syscon,
            // The drive keeps the power of the disc in its own state.
            umd_drive: _,
        } = self;
        if syscon.is_some() {
            file.saved_by(syscon::port::DEVICE);
        }
        file.section(id, |section| {
            section.value(inputs)?;
            section.value(outputs)?;
            section.value(output_enable)?;
            section.value(input_enable)?;
            section.value(falling_edge)?;
            section.value(rising_edge)?;
            section.value(interrupt_enable)?;
            section.value(interrupt_state)?;
            section.value(capture_pins)
        })
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
