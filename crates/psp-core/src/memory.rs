use crate::{address::PhysAddr, fault::Fault};

pub const BOOT_ROM_SIZE: usize = 0x1000;
const RESET_VECTOR: u32 = 0x1FC0_0000;
const SHARED_RAM: u32 = 0x1FD0_0000;

struct Region {
    base: u32,
    data: Vec<u8>,
    writable: bool,
}

impl Region {
    fn ram(base: u32, size: usize) -> Self {
        let data = vec![0; size];
        Self {
            base,
            data,
            writable: true,
        }
    }

    fn offset(&self, at: PhysAddr, size: usize) -> Option<usize> {
        let offset = at.0.checked_sub(self.base)? as usize;
        (offset.checked_add(size)? <= self.data.len()).then_some(offset)
    }
}

/// All RAM and the boot ROM. See docs/hardware/memory.md.
pub struct Memory {
    regions: Vec<Region>,
}

impl Memory {
    pub fn new(boot_rom: [u8; BOOT_ROM_SIZE]) -> Self {
        let rom = Region {
            base: RESET_VECTOR,
            data: boot_rom.to_vec(),
            writable: false,
        };
        Self {
            // Main RAM is first because the CPU uses it most.
            regions: vec![
                Region::ram(0x0800_0000, 32 << 20),
                Region::ram(0x0001_0000, 16 << 10),
                Region::ram(0x0400_0000, 2 << 20),
                Region::ram(SHARED_RAM, 8 << 10),
                rom,
            ],
        }
    }

    /// The Media Engine has its own RAM at address 0.
    pub(crate) fn local_ram() -> Self {
        Self {
            regions: vec![Region::ram(0, 2 << 20)],
        }
    }

    pub fn contains(&self, at: PhysAddr) -> bool {
        self.regions
            .iter()
            .any(|region| region.offset(at, 1).is_some())
    }

    pub(crate) fn overlaps(&self, start: u32, end: u32) -> bool {
        self.regions
            .iter()
            .any(|region| start < region.base + region.data.len() as u32 && region.base < end)
    }

    pub fn read<const N: usize>(&self, at: PhysAddr) -> Result<[u8; N], Fault> {
        check_alignment(at, N)?;
        let mut data = [0; N];
        data.copy_from_slice(self.slice(at, N)?);
        Ok(data)
    }

    pub fn write<const N: usize>(&mut self, at: PhysAddr, data: [u8; N]) -> Result<(), Fault> {
        check_alignment(at, N)?;
        self.slice_mut(at, N)?.copy_from_slice(&data);
        Ok(())
    }

    pub fn slice(&self, at: PhysAddr, size: usize) -> Result<&[u8], Fault> {
        self.regions
            .iter()
            .find_map(|region| {
                region
                    .offset(at, size)
                    .map(|start| &region.data[start..][..size])
            })
            .ok_or(Fault::Unmapped(at))
    }

    pub fn slice_mut(&mut self, at: PhysAddr, size: usize) -> Result<&mut [u8], Fault> {
        for region in &mut self.regions {
            if let Some(start) = region.offset(at, size) {
                if !region.writable {
                    return Err(Fault::ReadOnly(at));
                }
                return Ok(&mut region.data[start..][..size]);
            }
        }
        Err(Fault::Unmapped(at))
    }

    /// A CPU reset removes the boot ROM. See docs/hardware/memory.md
    pub fn hide_boot_rom(&mut self) {
        self.regions.retain(|region| region.writable);
        for region in &mut self.regions {
            if region.base == SHARED_RAM {
                region.base = RESET_VECTOR;
            }
        }
    }
}

pub(crate) fn check_alignment(at: PhysAddr, size: usize) -> Result<(), Fault> {
    if (at.0 as usize).is_multiple_of(size) {
        Ok(())
    } else {
        Err(Fault::Unaligned(at))
    }
}
