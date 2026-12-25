//! A serial port. See docs/hardware/uart.md.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};

const DATA: u32 = 0x00;
const RECEIVE_ERRORS: u32 = 0x04;
const STATUS: u32 = 0x18;
const DIVISOR: u32 = 0x24;
const DIVISOR_FRACTION: u32 = 0x28;
const LINE_CONTROL: u32 = 0x2C;
const CONTROL: u32 = 0x30;
const QUEUE_LEVELS: u32 = 0x34;
const INTERRUPT_ENABLE: u32 = 0x38;
const INTERRUPT_CLEAR: u32 = 0x44;

const RECEIVE_EMPTY: u32 = 1 << 4;
const TRANSMIT_EMPTY: u32 = 1 << 7;
const RECEIVE_INTERRUPT: u32 = 1 << 4;
/// Bit 0 is the UART, and bit 8 is its transmitter.
const TRANSMITTER_ON: u32 = 1 << 8 | 1;

/// The bytes go out immediately, and no data comes in.
pub struct Uart {
    /// The name in a fault.
    name: &'static str,
    output: Vec<u8>,
    divisor: u32,
    divisor_fraction: u32,
    line_control: u32,
    control: u32,
    queue_levels: u32,
    /// No data comes in, so the receive interrupt is never active.
    interrupt_enable: u32,
}

impl Uart {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            output: Vec::new(),
            divisor: 0,
            divisor_fraction: 0,
            line_control: 0,
            control: 0,
            queue_levels: 0,
            interrupt_enable: 0,
        }
    }

    /// The bytes that the program sent after the last call.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.output)
    }

    /// Puts bytes back that nobody took.
    pub(crate) fn put_output(&mut self, output: Vec<u8>) {
        self.output = output;
    }

    fn send(&mut self, value: u32) -> Result<(), Fault> {
        if self.control & TRANSMITTER_ON != TRANSMITTER_ON {
            let what = "a write while the control value is";
            return Err(self.unsupported(what, self.control));
        }
        self.output.push(value as u8);
        Ok(())
    }

    fn unknown_register(&self, offset: u32) -> Fault {
        Fault::Register {
            device: self.name,
            offset,
        }
    }

    fn unsupported(&self, what: &'static str, value: u32) -> Fault {
        Fault::Unsupported {
            device: self.name,
            what,
            value,
        }
    }
}

impl Device for Uart {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        const EMPTY: u32 = TRANSMIT_EMPTY | RECEIVE_EMPTY;
        match offset {
            DATA => Err(self.unsupported("a read of the empty queue, status", EMPTY)),
            STATUS => Ok(EMPTY),
            DIVISOR => Ok(self.divisor),
            DIVISOR_FRACTION => Ok(self.divisor_fraction),
            LINE_CONTROL => Ok(self.line_control),
            CONTROL => Ok(self.control),
            QUEUE_LEVELS => Ok(self.queue_levels),
            INTERRUPT_ENABLE => Ok(self.interrupt_enable),
            RECEIVE_ERRORS | INTERRUPT_CLEAR => Ok(0),
            _ => Err(self.unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            DATA => self.send(value)?,
            DIVISOR => self.divisor = value,
            DIVISOR_FRACTION => self.divisor_fraction = value,
            LINE_CONTROL => self.line_control = value,
            CONTROL => self.control = value,
            QUEUE_LEVELS => self.queue_levels = value,
            INTERRUPT_ENABLE if value & !RECEIVE_INTERRUPT == 0 => self.interrupt_enable = value,
            INTERRUPT_ENABLE => return Err(self.unsupported("the interrupt enable value", value)),
            RECEIVE_ERRORS | INTERRUPT_CLEAR => {}
            _ => return Err(self.unknown_register(offset)),
        }
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: self.name,
            version: 1,
        };
        let Self {
            // The name of the section.
            name: _,
            output,
            divisor,
            divisor_fraction,
            line_control,
            control,
            queue_levels,
            interrupt_enable,
        } = self;
        file.section(id, |section| {
            // The program takes this text, so the port has no limit.
            section.list(output, usize::MAX)?;
            section.value(divisor)?;
            section.value(divisor_fraction)?;
            section.value(line_control)?;
            section.value(control)?;
            section.value(queue_levels)?;
            section.value(interrupt_enable)
        })
    }
}
