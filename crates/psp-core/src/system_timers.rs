use crate::{device::Device, fault::Fault, memory::Memory};

#[derive(Default)]
pub struct SystemTimers;

impl Device for SystemTimers {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}
