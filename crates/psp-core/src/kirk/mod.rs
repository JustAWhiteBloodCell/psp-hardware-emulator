//! The cryptographic device. See docs/hardware/kirk.md.

mod commands;
mod console;
mod encryption;
pub mod keys;
mod signature;

use crate::{
    address::PhysAddr,
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    warning::{Warning, Warnings},
};
use commands::Job;
use keys::Keys;

const DEVICE: &str = "KIRK";

const ERROR: u32 = 0x08;
const START: u32 = 0x0C;
const COMMAND: u32 = 0x10;
const RESULT: u32 = 0x14;
const STATUS: u32 = 0x1C;
const INTERRUPT_ENABLE: u32 = 0x20;
const INTERRUPT_DISABLE: u32 = 0x24;
const COMMAND_END: u32 = 0x28;
const SOURCE: u32 = 0x2C;
const TARGET: u32 = 0x30;

const RESET: u32 = 1;
const START_PHASE_1: u32 = 1;
const PHASE_1_COMPLETE: u32 = 1;
const INTERRUPT: u64 = 1 << 24;

/// Each command ends immediately and in phase 1.
pub struct Kirk {
    keys: Keys,
    random_seed: [u8; 32],
    /// The seed of command 15, and then the last number of command 14.
    random: Option<[u8; 20]>,
    command: u32,
    result: u32,
    status: u32,
    /// The status bits that the program did not complete.
    pending: u32,
    enabled: u32,
    source: u32,
    target: u32,
    warnings: Warnings,
}

impl Kirk {
    /// The keys are not state, and the warnings are for the report of the run.
    pub(crate) fn reset(&mut self) {
        let Self {
            keys: _,
            random_seed: _,
            random,
            command,
            result,
            status,
            pending,
            enabled,
            source,
            target,
            warnings: _,
        } = self;
        *random = None;
        for register in [command, result, status, pending, enabled, source, target] {
            *register = 0;
        }
    }

    /// The seed replaces the random hardware, so that each run gives the same result.
    pub fn new(keys: Keys, random_seed: [u8; 32]) -> Self {
        Self {
            keys,
            random_seed,
            random: None,
            command: 0,
            result: 0,
            status: 0,
            pending: 0,
            enabled: 0,
            source: 0,
            target: 0,
            warnings: Warnings::new(DEVICE),
        }
    }

    fn start(&mut self, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        if value != START_PHASE_1 {
            return Err(unsupported("start value", value));
        }
        self.status = 0;
        self.pending = 0;
        let mut job = Job {
            keys: &self.keys,
            random_seed: &self.random_seed,
            random: &mut self.random,
            source: PhysAddr(self.source),
            target: PhysAddr(self.target),
            memory,
            warnings: &mut self.warnings,
        };
        self.result = job.run(self.command)? as u32;
        self.status = PHASE_1_COMPLETE;
        self.pending = self.status;
        Ok(())
    }
}

impl Device for Kirk {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            // The reset is complete. See docs/hardware/kirk.md#error-register
            ERROR => Ok(0),
            // A command ends immediately. See docs/hardware/kirk.md#emulation
            START => Ok(0),
            INTERRUPT_ENABLE => Ok(self.enabled),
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
            ERROR if value == RESET => self.reset(),
            ERROR => return Err(unsupported("error register value", value)),
            START => self.start(value, memory)?,
            COMMAND => self.command = value,
            SOURCE => self.source = value,
            TARGET => self.target = value,
            INTERRUPT_ENABLE => self.enabled |= value,
            INTERRUPT_DISABLE => self.enabled &= !value,
            // The status stays until the next start. See docs/hardware/kirk.md#emulation
            COMMAND_END => self.pending &= !value,
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    fn interrupts(&self) -> u64 {
        if self.pending & self.enabled == 0 {
            0
        } else {
            INTERRUPT
        }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            // The file must never contain the keys of the user.
            keys: _,
            // Each run has the same one.
            random_seed: _,
            random,
            command,
            result,
            status,
            pending,
            enabled,
            source,
            target,
            warnings,
        } = self;
        file.section(id, |section| {
            section.value(random)?;
            section.value(command)?;
            section.value(result)?;
            section.value(status)?;
            section.value(pending)?;
            section.value(enabled)?;
            section.value(source)?;
            section.value(target)?;
            section.value(warnings)
        })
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
