//! The serial port for debug text. See docs/hardware/uart.md.

use crate::{device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "debug UART";
const DATA: u32 = 0x00;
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
/// Bit 0 is the UART, and bit 8 is its transmitter.
const TRANSMITTER_ON: u32 = 1 << 8 | 1;

/// The text goes out immediately, and no data comes in.
#[derive(Default)]
pub struct DebugUart {
    output: Vec<u8>,
    divisor: u32,
    divisor_fraction: u32,
    line_control: u32,
    control: u32,
    queue_levels: u32,
}

impl DebugUart {
    /// The bytes that the program sent after the last call.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.output)
    }

    fn send(&mut self, value: u32) -> Result<(), Fault> {
        if self.control & TRANSMITTER_ON != TRANSMITTER_ON {
            let what = "a write while the control value is";
            return Err(unsupported(what, self.control));
        }
        self.output.push(value as u8);
        Ok(())
    }
}

impl Device for DebugUart {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        const EMPTY: u32 = TRANSMIT_EMPTY | RECEIVE_EMPTY;
        match offset {
            DATA => Err(unsupported("a read of the empty queue, status", EMPTY)),
            STATUS => Ok(EMPTY),
            DIVISOR => Ok(self.divisor),
            DIVISOR_FRACTION => Ok(self.divisor_fraction),
            LINE_CONTROL => Ok(self.line_control),
            CONTROL => Ok(self.control),
            QUEUE_LEVELS => Ok(self.queue_levels),
            // We refuse all other values of the enable register, so nothing is active.
            INTERRUPT_ENABLE | INTERRUPT_CLEAR => Ok(0),
            _ => Err(unknown_register(offset)),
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
            INTERRUPT_ENABLE if value == 0 => {}
            INTERRUPT_ENABLE => return Err(unsupported("the interrupt enable value", value)),
            INTERRUPT_CLEAR => {}
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }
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
