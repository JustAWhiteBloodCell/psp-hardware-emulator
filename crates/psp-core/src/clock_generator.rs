//! The chip that makes the clock signals of the board. See docs/hardware/i2c.md#clock-generator.

use crate::{
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

const ALL_REGISTERS: u8 = 0;
const ONE_REGISTER: u8 = 0x80;
const CLOCK_CONTROL: u8 = 0x81;
const SPREAD_SPECTRUM: u8 = 0x82;

pub struct ClockGenerator {
    registers: [u8; 3],
    /// The last command that selected registers for a read.
    selection: u8,
}

impl ClockGenerator {
    /// The registers are the revision, the clock control and the spread spectrum.
    pub fn new(registers: [u8; 3]) -> Self {
        Self {
            registers,
            selection: ALL_REGISTERS,
        }
    }

    pub(crate) fn write(&mut self, data: &[u8]) -> Result<(), Fault> {
        match data {
            &[command @ (ALL_REGISTERS | ONE_REGISTER..=SPREAD_SPECTRUM)] => {
                self.selection = command;
                Ok(())
            }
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

    pub(crate) fn read(&self, length: usize) -> Result<Vec<u8>, Fault> {
        if self.selection == ALL_REGISTERS {
            return Ok(self.read_all(length));
        }
        if length != 1 {
            let what = "a read of one register with this number of bytes:";
            return Err(unsupported(what, length as u32));
        }
        let number = usize::from(self.selection - ONE_REGISTER);
        Ok(vec![self.registers[number]])
    }

    /// The number of registers comes first, and zeros follow the registers.
    fn read_all(&self, length: usize) -> Vec<u8> {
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
        let Self {
            registers,
            selection,
        } = self;
        section.value(registers)?;
        section.value(selection)?;
        let is_known = matches!(*selection, ALL_REGISTERS | ONE_REGISTER..=SPREAD_SPECTRUM);
        section.check(is_known, "the selected clock register")
    }
}
