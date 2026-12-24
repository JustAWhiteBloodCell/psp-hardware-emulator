//! The chip that makes the clock signals of the board. See docs/hardware/i2c.md#clock-generator.

use crate::fault::Fault;

const ALL_REGISTERS: u8 = 0;

pub struct ClockGenerator {
    registers: [u8; 3],
}

impl ClockGenerator {
    /// The registers are the revision, the clock control and the spread spectrum.
    pub fn new(registers: [u8; 3]) -> Self {
        Self { registers }
    }

    #[expect(clippy::unused_self, reason = "the only command changes no register")]
    pub(crate) fn write(&mut self, data: &[u8]) -> Result<(), Fault> {
        match data {
            [ALL_REGISTERS] => Ok(()),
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
