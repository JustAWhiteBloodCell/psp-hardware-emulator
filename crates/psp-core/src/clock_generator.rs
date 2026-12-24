//! The chip that makes the clock signals of the board. See docs/hardware/i2c.md#clock-generator.

use crate::{
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

const ALL_REGISTERS: u8 = 0;
const CLOCK_CONTROL: u8 = 0x81;
const SPREAD_SPECTRUM: u8 = 0x82;

pub struct ClockGenerator {
    registers: [u8; 3],
}

impl ClockGenerator {
    /// The registers are the revision, the clock control and the spread spectrum.
    pub fn new(registers: [u8; 3]) -> Self {
        Self { registers }
    }

    pub(crate) fn write(&mut self, data: &[u8]) -> Result<(), Fault> {
        match data {
            [ALL_REGISTERS] => Ok(()),
            [CLOCK_CONTROL, value] => {
                self.registers[1] = *value;
                Ok(())
            }
            [SPREAD_SPECTRUM, value] => {
                self.registers[2] = *value;
                Ok(())
            }
            [command, _] => Err(unsupported("a write with the command", (*command).into())),
            [command, ..] => Err(unsupported("the command", (*command).into())),
            [] => Err(unsupported("a write with this number of bytes:", 0)),
        }
    }

    /// The number of registers comes first, and zeros follow the registers.
    pub(crate) fn read(&self, length: usize) -> Vec<u8> {
        let mut data = vec![self.registers.len() as u8];
        data.extend(self.registers);
        data.resize(length, 0);
        data
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "clock generator",
        what,
        value,
    }
}

impl Value for ClockGenerator {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { registers } = self;
        section.value(registers)
    }
}
