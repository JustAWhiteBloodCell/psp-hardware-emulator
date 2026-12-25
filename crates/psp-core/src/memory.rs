use crate::{
    address::PhysAddr,
    cpu::{Decoded, Instruction},
    decoded_code::DecodedCode,
    fault::Fault,
    saved_state::{SectionId, StateError, StateFile},
};

pub const BOOT_ROM_SIZE: usize = 0x1000;
const MAIN_RAM: u32 = 0x0800_0000;
const MAIN_RAM_SIZE: usize = 32 << 20;
/// The CPU uses it most, so it is the first region. `take_main_ram` needs this also.
const FIRST: usize = 0;
const RESET_VECTOR: u32 = 0x1FC0_0000;
const SHARED_RAM: u32 = 0x1FD0_0000;

const MAP: SectionId = SectionId {
    name: "memory map",
    version: 1,
};

struct Region {
    name: &'static str,
    base: u32,
    data: Vec<u8>,
    writable: bool,
}

impl Region {
    fn ram(name: &'static str, base: u32, size: usize) -> Self {
        let data = vec![0; size];
        Self {
            name,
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
    /// It must agree with the first region. See docs/design.md#decoded-code
    decoded: DecodedCode,
}

impl Memory {
    pub fn new(boot_rom: [u8; BOOT_ROM_SIZE]) -> Self {
        let rom = Region {
            name: "boot ROM",
            base: RESET_VECTOR,
            data: boot_rom.to_vec(),
            writable: false,
        };
        Self {
            regions: vec![
                Region::ram("main RAM", MAIN_RAM, MAIN_RAM_SIZE),
                Region::ram("scratchpad", 0x0001_0000, 16 << 10),
                Region::ram("graphics memory", 0x0400_0000, 2 << 20),
                Region::ram("shared RAM", SHARED_RAM, 8 << 10),
                rom,
            ],
            decoded: DecodedCode::new(MAIN_RAM_SIZE),
        }
    }

    /// The Media Engine has its own RAM at address 0.
    pub fn local_ram() -> Self {
        Self {
            regions: vec![Region::ram("local RAM", 0, 2 << 20)],
            decoded: DecodedCode::default(),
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
        self.load(at).ok_or(Fault::Unmapped(at))
    }

    /// The value at an address with the correct alignment, or nothing if there is no memory.
    pub(crate) fn load<const N: usize>(&self, at: PhysAddr) -> Option<[u8; N]> {
        self.regions.iter().find_map(|region| {
            let offset = at.0.checked_sub(region.base)? as usize;
            region.data.get(offset..)?.first_chunk().copied()
        })
    }

    /// The decoded instruction at this address, if it is in the main RAM.
    pub(crate) fn decoded(&mut self, at: PhysAddr) -> Option<Decoded> {
        let offset = at.0.wrapping_sub(MAIN_RAM) as usize;
        if offset >= MAIN_RAM_SIZE {
            return None;
        }
        let kept = self.decoded.get(offset);
        if !kept.is_empty() {
            return Some(kept);
        }
        let new = Decoded::new(Instruction(u32::from_le_bytes(self.load(at)?)));
        self.decoded.keep(offset, new);
        Some(new)
    }

    pub fn write<const N: usize>(&mut self, at: PhysAddr, data: [u8; N]) -> Result<(), Fault> {
        check_alignment(at, N)?;
        self.store(at, data).ok_or(Fault::Unmapped(at))?
    }

    /// Writes to an address with the correct alignment. The result is nothing if there is no
    /// memory.
    pub(crate) fn store<const N: usize>(
        &mut self,
        at: PhysAddr,
        data: [u8; N],
    ) -> Option<Result<(), Fault>> {
        let mut regions = self.regions.iter_mut().enumerate();
        regions.find_map(|(number, region)| {
            let offset = at.0.checked_sub(region.base)? as usize;
            let place = region.data.get_mut(offset..)?.first_chunk_mut()?;
            if !region.writable {
                return Some(Err(Fault::ReadOnly(at)));
            }
            *place = data;
            if number == FIRST {
                let words = (offset..offset + N).step_by(4);
                words.for_each(|word| self.decoded.forget_word(word));
            }
            Some(Ok(()))
        })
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
        for (number, region) in self.regions.iter_mut().enumerate() {
            if let Some(start) = region.offset(at, size) {
                if !region.writable {
                    return Err(Fault::ReadOnly(at));
                }
                if number == FIRST {
                    self.decoded.forget(start, size);
                }
                return Ok(&mut region.data[start..][..size]);
            }
        }
        Err(Fault::Unmapped(at))
    }

    /// Tells if a program can read the boot ROM.
    pub fn has_boot_rom(&self) -> bool {
        self.regions.iter().any(|region| !region.writable)
    }

    /// The boot ROM is not in the state, because it is a file of the user.
    pub fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        self.decoded.forget_all();
        let had_boot_rom = self.has_boot_rom();
        let mut has_boot_rom = had_boot_rom;
        file.section(MAP, |section| {
            section.value(&mut has_boot_rom)?;
            section.check(had_boot_rom || !has_boot_rom, "a boot ROM")
        })?;
        if !has_boot_rom {
            self.hide_boot_rom();
        }
        for region in self.regions.iter_mut().filter(|region| region.writable) {
            let Region {
                name,
                base: _,
                data,
                writable: _,
            } = region;
            let id = SectionId { name, version: 1 };
            file.section(id, |section| section.bytes(data))?;
        }
        Ok(())
    }

    /// Exchanges the main RAM, which is the first region.
    pub(crate) fn take_main_ram(&mut self, old: &mut Self) {
        self.decoded.forget_all();
        old.decoded.forget_all();
        let regions = self.regions.iter_mut().zip(&mut old.regions);
        for (new, old) in regions.take(1) {
            std::mem::swap(new, old);
        }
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
