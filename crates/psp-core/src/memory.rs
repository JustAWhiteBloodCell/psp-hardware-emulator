use crate::{address::PhysAddr, fault::Fault};

pub const BOOT_ROM_SIZE: usize = 0x1000;

/// All RAM and the boot ROM. See docs/hardware/memory.md.
pub struct Memory {}

impl Memory {
    pub fn new(_boot_rom: [u8; BOOT_ROM_SIZE]) -> Self {
        Self {}
    }

    pub fn contains(&self, _at: PhysAddr) -> bool {
        false
    }

    pub fn read<const N: usize>(&self, at: PhysAddr) -> Result<[u8; N], Fault> {
        Err(Fault::Unmapped(at))
    }

    pub fn write<const N: usize>(&mut self, at: PhysAddr, _data: [u8; N]) -> Result<(), Fault> {
        Err(Fault::Unmapped(at))
    }

    pub fn slice(&self, at: PhysAddr, _size: usize) -> Result<&[u8], Fault> {
        Err(Fault::Unmapped(at))
    }

    pub fn slice_mut(&mut self, at: PhysAddr, _size: usize) -> Result<&mut [u8], Fault> {
        Err(Fault::Unmapped(at))
    }

    /// A CPU reset removes the boot ROM. See docs/hardware/boot.md#why-the-boot-rom-is-important
    pub fn hide_boot_rom(&mut self) {}
}
