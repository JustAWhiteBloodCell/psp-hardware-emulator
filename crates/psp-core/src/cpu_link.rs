//! How the two CPUs talk to each other. See docs/hardware/sysreg.md#two-cpus

use crate::fault::Fault;

/// The PSP has two CPUs of the same type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Processor {
    Main,
    MediaEngine,
}

/// The interrupt that each CPU can send to the other one, and their semaphore.
#[derive(Debug, Default)]
pub struct CpuLink {
    semaphore: u32,
}

impl CpuLink {
    pub fn send_interrupt(&mut self, _from: Processor, _value: u32) -> Result<(), Fault> {
        Ok(())
    }

    /// Tells if the other CPU sent an interrupt, and removes it.
    pub fn take_interrupt(&mut self, _to: Processor) -> bool {
        false
    }

    pub fn semaphore(&self) -> u32 {
        self.semaphore
    }

    pub fn write_semaphore(&mut self, _from: Processor, _value: u32) -> Result<(), Fault> {
        Ok(())
    }
}
