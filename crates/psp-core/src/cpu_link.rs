//! How the two CPUs talk to each other. See docs/hardware/sysreg.md#two-cpus

use crate::{
    fault::Fault,
    processor::Processor,
    saved_state::{Section, StateError, Value},
};

const DEVICE: &str = "system registers";
const SEND: u32 = 1;
const FREE: u32 = 0;

/// The interrupt that each CPU can send to the other one, and their semaphore.
#[derive(Debug, Default)]
pub struct CpuLink {
    to_main: bool,
    to_media_engine: bool,
    semaphore: u32,
}

impl CpuLink {
    pub fn send_interrupt(&mut self, from: Processor, value: u32) -> Result<(), Fault> {
        refuse(value & !SEND, "the CPU interrupt bits")?;
        let signal = match from {
            Processor::Main => &mut self.to_media_engine,
            Processor::MediaEngine => &mut self.to_main,
        };
        *signal |= value & SEND != 0;
        Ok(())
    }

    /// Tells if the other CPU sent an interrupt, and removes it.
    pub fn take_interrupt(&mut self, to: Processor) -> bool {
        std::mem::take(match to {
            Processor::Main => &mut self.to_main,
            Processor::MediaEngine => &mut self.to_media_engine,
        })
    }

    /// Tells if this CPU did not take its interrupt yet.
    pub fn calls(&self, to: Processor) -> bool {
        match to {
            Processor::Main => self.to_main,
            Processor::MediaEngine => self.to_media_engine,
        }
    }

    pub fn semaphore(&self) -> u32 {
        self.semaphore
    }

    /// A write has no effect if the other CPU has the lock.
    pub fn write_semaphore(&mut self, from: Processor, value: u32) -> Result<(), Fault> {
        refuse(value & !lock(from), "the semaphore value")?;
        if self.semaphore == FREE || self.semaphore == lock(from) {
            self.semaphore = value;
        }
        Ok(())
    }
}

/// The value of this CPU in the semaphore.
fn lock(processor: Processor) -> u32 {
    match processor {
        Processor::Main => 1,
        Processor::MediaEngine => 2,
    }
}

fn refuse(unknown: u32, what: &'static str) -> Result<(), Fault> {
    if unknown == 0 {
        return Ok(());
    }
    Err(Fault::Unsupported {
        device: DEVICE,
        what,
        value: unknown,
    })
}

impl Value for CpuLink {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            to_main,
            to_media_engine,
            semaphore,
        } = self;
        section.value(to_main)?;
        section.value(to_media_engine)?;
        section.value(semaphore)
    }
}
