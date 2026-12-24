//! The ATA controller of the UMD drive. See docs/hardware/umd.md#ata-controller.

use crate::{device::Device, fault::Fault, memory::Memory};

#[derive(Default)]
pub struct Ata {}

impl Device for Ata {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(Fault::Register {
            device: "Ata",
            offset,
        })
    }

    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        self.read(offset).map(drop)
    }
}
