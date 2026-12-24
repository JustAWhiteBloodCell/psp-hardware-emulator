//! The cryptographic device. See docs/hardware/kirk.md.

mod commands;
pub mod keys;

use crate::{address::PhysAddr, device::Device, fault::Fault, memory::Memory};
use commands::Job;
use keys::Keys;

const DEVICE: &str = "KIRK";

const START: u32 = 0x0C;
const COMMAND: u32 = 0x10;
const RESULT: u32 = 0x14;
const STATUS: u32 = 0x1C;
const COMMAND_END: u32 = 0x28;
const SOURCE: u32 = 0x2C;
const TARGET: u32 = 0x30;

const START_PHASE_1: u32 = 1;
const PHASE_1_COMPLETE: u32 = 1;

/// Each command ends immediately and in phase 1.
pub struct Kirk {
    keys: Keys,
    random_seed: [u8; 32],
    command: u32,
    result: u32,
    status: u32,
    source: u32,
    target: u32,
}

impl Kirk {
    /// The seed replaces the random hardware, so that each run gives the same result.
    pub fn new(keys: Keys, random_seed: [u8; 32]) -> Self {
        Self {
            keys,
            random_seed,
            command: 0,
            result: 0,
            status: 0,
            source: 0,
            target: 0,
        }
    }

    fn start(&mut self, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        if value != START_PHASE_1 {
            return Err(unsupported("start value", value));
        }
        self.status = 0;
        let mut job = Job {
            keys: &self.keys,
            random_seed: &self.random_seed,
            source: PhysAddr(self.source),
            target: PhysAddr(self.target),
            memory,
        };
        self.result = job.run(self.command)? as u32;
        self.status = PHASE_1_COMPLETE;
        Ok(())
    }
}

impl Device for Kirk {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            COMMAND => Ok(self.command),
            RESULT => Ok(self.result),
            STATUS => Ok(self.status),
            SOURCE => Ok(self.source),
            TARGET => Ok(self.target),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        match offset {
            START => self.start(value, memory)?,
            COMMAND => self.command = value,
            SOURCE => self.source = value,
            TARGET => self.target = value,
            // The status stays until the next start. See docs/hardware/kirk.md#emulation
            COMMAND_END => {}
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
