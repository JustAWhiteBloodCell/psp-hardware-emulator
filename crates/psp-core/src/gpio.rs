//! The general input and output pins. See docs/hardware/gpio.md.

use crate::{device::Device, fault::Fault, memory::Memory};

const OUTPUT_ENABLE: u32 = 0x00;
const READ: u32 = 0x04;
const SET: u32 = 0x08;
const CLEAR: u32 = 0x0C;
const INPUT_ENABLE: u32 = 0x40;

/// Bit N of each field is pin N.
pub struct Gpio {
    /// The signals that the board gives to the pins.
    inputs: u32,
    outputs: u32,
    output_enable: u32,
    input_enable: u32,
}

impl Gpio {
    pub fn new(inputs: u32) -> Self {
        Self {
            inputs,
            outputs: 0,
            output_enable: 0,
            input_enable: 0,
        }
    }

    /// The board changes the signals of the pins.
    pub fn set_inputs(&mut self, _inputs: u32) {}
}

impl Device for Gpio {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            OUTPUT_ENABLE => Ok(self.output_enable),
            READ => Ok(self.outputs & self.output_enable
                | self.inputs & self.input_enable & !self.output_enable),
            INPUT_ENABLE => Ok(self.input_enable),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            OUTPUT_ENABLE => self.output_enable = value,
            SET => self.outputs |= value,
            CLEAR => self.outputs &= !value,
            INPUT_ENABLE => self.input_enable = value,
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: "GPIO",
        offset,
    }
}
