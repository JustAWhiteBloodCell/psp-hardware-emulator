//! The audio output and input. See docs/hardware/audio.md.

use crate::{device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "audio";

#[derive(Default)]
pub struct Audio {}

impl Device for Audio {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Err(unknown_register(offset))
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
