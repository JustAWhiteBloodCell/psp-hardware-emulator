//! How the two CPUs talk to each other. See docs/hardware/sysreg.md#two-cpus

use crate::fault::Fault;

const DEVICE: &str = "system registers";
const SEND: u32 = 1;
const FREE: u32 = 0;

/// The PSP has two CPUs of the same type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Processor {
    Main,
    MediaEngine,
}

impl Processor {
    /// The value of this CPU in the semaphore.
    fn lock(self) -> u32 {
        match self {
            Self::Main => 1,
            Self::MediaEngine => 2,
        }
    }
}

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

    pub fn semaphore(&self) -> u32 {
        self.semaphore
    }

    /// A write has no effect if the other CPU has the lock.
    pub fn write_semaphore(&mut self, from: Processor, value: u32) -> Result<(), Fault> {
        refuse(value & !from.lock(), "the semaphore value")?;
        if self.semaphore == FREE || self.semaphore == from.lock() {
            self.semaphore = value;
        }
        Ok(())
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
