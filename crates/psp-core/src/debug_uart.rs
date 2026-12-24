//! The serial port for debug text. See docs/hardware/uart.md.

use crate::{device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "debug UART";

#[derive(Default)]
pub struct DebugUart {}

impl DebugUart {
    /// The bytes that the program sent after the last call.
    pub fn take_output(&mut self) -> Vec<u8> {
        Vec::new()
    }
}

impl Device for DebugUart {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Err(unknown_register(offset))
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
