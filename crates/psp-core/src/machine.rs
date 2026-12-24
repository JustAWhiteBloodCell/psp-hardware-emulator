use crate::{
    bus::Bus,
    cpu::{Cpu, Stop},
    fault::Fault,
    kirk::keys::Keys,
    memory::{BOOT_ROM_SIZE, Memory},
    nand::NandImage,
};

pub struct Machine {
    pub cpu: Cpu,
    pub bus: Bus,
}

impl Machine {
    pub fn new(boot_rom: [u8; BOOT_ROM_SIZE], _: NandImage, _: Keys) -> Self {
        Self {
            cpu: Cpu::new(),
            bus: Bus::new(Memory::new(boot_rom)),
        }
    }

    pub fn step(&mut self) -> Result<(), Stop> {
        Ok(())
    }

    pub fn is_interrupt_active(&self) -> bool {
        false
    }

    pub fn picture(&self) -> Result<Option<Vec<u8>>, Fault> {
        Ok(None)
    }
}
