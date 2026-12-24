use crate::{fault::Fault, memory::Memory};

/// One block of 32-bit registers. Offsets start at its base address.
pub trait Device {
    fn read(&mut self, offset: u32) -> Result<u32, Fault>;

    /// A write can start a copy, so it also receives the memory.
    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault>;

    /// The interrupt lines that are active now. Bit N is interrupt N of the PSP.
    fn interrupts(&self) -> u64 {
        0
    }
}
