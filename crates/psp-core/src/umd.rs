//! The UMD controller. See docs/hardware/umd.md.

use crate::{device::Device, fault::Fault, memory::Memory};

#[derive(Default)]
pub struct Umd {}

impl Device for Umd {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(Fault::Register {
            device: "Umd",
            offset,
        })
    }

    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        self.read(offset).map(drop)
    }
}
