use crate::{device::Device, fault::Fault, memory::Memory};

#[derive(Default)]
pub struct InterruptController;

impl InterruptController {
    pub fn set_lines(&mut self, _: u64) {}

    pub fn is_active(&self) -> bool {
        false
    }
}

impl Device for InterruptController {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}
