use crate::{
    address::PhysAddr,
    closed_memory::{Closed, NewerData},
    cpu::{Decoded, FastMemory, Instruction},
    decoded_code::DecodedCode,
    fault::Fault,
    saved_state::{SectionId, StateError, StateFile},
};
use std::{cell::RefCell, rc::Rc};

pub const BOOT_ROM_SIZE: usize = 0x1000;
const MAIN_RAM: u32 = 0x0800_0000;
const MAIN_RAM_SIZE: usize = 32 << 20;
/// The CPU uses it most, so it is the first region. `take_main_ram` needs this also.
const FIRST: usize = 0;
const RESET_VECTOR: u32 = 0x1FC0_0000;
const SHARED_RAM: u32 = 0x1FD0_0000;

const GRAPHICS_MEMORY: u32 = 0x0400_0000;
const GRAPHICS_MEMORY_SIZE: usize = 2 << 20;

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
    /// The data of the graphics memory, if a different part has newer data.
    closed: Option<Closed>,
    openings: u64,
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
                Region::ram("graphics memory", GRAPHICS_MEMORY, GRAPHICS_MEMORY_SIZE),
                Region::ram("shared RAM", SHARED_RAM, 8 << 10),
                rom,
            ],
            decoded: DecodedCode::new(MAIN_RAM_SIZE),
            closed: None,
            openings: 0,
        }
    }

    /// Only the graphics memory, with this data.
    pub(crate) fn graphics_memory(data: Vec<u8>) -> Self {
        let region = Region {
            name: "graphics memory",
            base: GRAPHICS_MEMORY,
            data,
            writable: true,
        };
        Self {
            regions: vec![region],
            decoded: DecodedCode::default(),
            closed: None,
            openings: 0,
        }
    }

    pub(crate) fn into_graphics_memory(mut self) -> Vec<u8> {
        self.graphics_data().map_or_default(std::mem::take)
    }

    fn graphics_data(&mut self) -> Option<&mut Vec<u8>> {
        let mut regions = self.regions.iter_mut();
        let region = regions.find(|region| region.base == GRAPHICS_MEMORY)?;
        Some(&mut region.data)
    }

    /// The part has newer data for the graphics memory. The next access by a different part gets
    /// that data first. See docs/design.md#closed-graphics-memory
    pub fn close(&mut self, part: Rc<RefCell<dyn NewerData>>) {
        if self.closed.is_none()
            && let Some(data) = self.graphics_data()
        {
            self.closed = Some(Closed::new(std::mem::take(data), part));
        }
    }

    /// Opens the graphics memory for the part with the newer data. It gets the old bytes, if there
    /// was no access.
    pub fn uncover(&mut self) -> Result<(), Fault> {
        let Some(closed) = self.closed.take() else {
            return Ok(());
        };
        self.openings += u64::from(closed.is_open());
        let new = closed.uncover()?;
        if let Some(data) = self.graphics_data() {
            *data = new;
        }
        Ok(())
    }

    /// How many times an access needed the newer data. This is not state of the console.
    pub fn openings(&self) -> u64 {
        self.openings + u64::from(self.closed.as_ref().is_some_and(Closed::is_open))
    }

    /// Opens the memory for a write, and tells if it was closed.
    #[cold]
    pub(crate) fn open_at(&mut self, at: PhysAddr) -> Result<bool, Fault> {
        match &self.closed {
            Some(closed) if is_graphics_memory(at) => closed.bytes()?,
            _ => return Ok(false),
        };
        self.uncover()?;
        Ok(true)
    }

    /// The data of the closed graphics memory.
    #[cold]
    fn closed_slice(&self, at: PhysAddr, size: usize) -> Result<&[u8], Fault> {
        match &self.closed {
            Some(closed) if is_graphics_memory(at) => {
                let start = (at.0 - GRAPHICS_MEMORY) as usize;
                let bytes = closed.bytes()?.get(start..start + size);
                bytes.ok_or(Fault::Unmapped(at))
            }
            _ => Err(Fault::Unmapped(at)),
        }
    }

    /// The Media Engine has its own RAM at address 0.
    pub fn local_ram() -> Self {
        Self {
            regions: vec![Region::ram("local RAM", 0, 2 << 20)],
            decoded: DecodedCode::default(),
            closed: None,
            openings: 0,
        }
    }

    pub fn contains(&self, at: PhysAddr) -> bool {
        self.closed.is_some() && is_graphics_memory(at)
            || self
                .regions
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
        if let Some(data) = self.load(at) {
            return Ok(data);
        }
        let data = self.closed_slice(at, N)?;
        data.first_chunk().copied().ok_or(Fault::Unmapped(at))
    }

    /// The value at an address with the correct alignment, or nothing if there is no memory. A
    /// closed memory also gives nothing.
    #[inline]
    pub(crate) fn load<const N: usize>(&self, at: PhysAddr) -> Option<[u8; N]> {
        self.regions.iter().find_map(|region| {
            let offset = at.0.checked_sub(region.base)? as usize;
            region.data.get(offset..)?.first_chunk().copied()
        })
    }

    /// The decoded instruction at this address, if it is in the main RAM.
    #[inline]
    pub(crate) fn decoded(&mut self, at: PhysAddr) -> Option<Decoded> {
        let offset = at.0.wrapping_sub(MAIN_RAM) as usize;
        if offset >= MAIN_RAM_SIZE {
            return None;
        }
        let kept = self.decoded.get(offset);
        if kept.is_empty() {
            self.decode(at, offset)
        } else {
            Some(kept)
        }
    }

    #[cold]
    fn decode(&mut self, at: PhysAddr, offset: usize) -> Option<Decoded> {
        let new = Decoded::new(Instruction(u32::from_le_bytes(self.load(at)?)));
        self.decoded.keep(offset, new);
        Some(new)
    }

    pub fn write<const N: usize>(&mut self, at: PhysAddr, data: [u8; N]) -> Result<(), Fault> {
        check_alignment(at, N)?;
        self.open_at(at)?;
        self.store(at, data).ok_or(Fault::Unmapped(at))?
    }

    /// Writes to an address with the correct alignment. The result is nothing if there is no
    /// memory. A closed memory also gives nothing.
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
        let open = self.regions.iter().find_map(|region| {
            region
                .offset(at, size)
                .map(|start| &region.data[start..][..size])
        });
        open.map_or_else(|| self.closed_slice(at, size), Ok)
    }

    pub fn slice_mut(&mut self, at: PhysAddr, size: usize) -> Result<&mut [u8], Fault> {
        self.open_at(at)?;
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
        self.open_at(PhysAddr(GRAPHICS_MEMORY))
            .map_err(StateError::WriteBack)?;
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

impl FastMemory for Memory {
    fn decoded(&mut self, at: PhysAddr) -> Option<Decoded> {
        Self::decoded(self, at)
    }

    fn first_entry(&self, at: PhysAddr) -> Option<usize> {
        let offset = at.0.checked_sub(MAIN_RAM)? as usize;
        self.decoded.first_entry(offset)
    }

    #[inline]
    fn entry(&self, number: usize) -> Decoded {
        self.decoded.at(number)
    }

    #[inline]
    fn load<const N: usize>(&mut self, at: PhysAddr) -> Option<[u8; N]> {
        Self::load(self, at)
    }

    fn store<const N: usize>(&mut self, at: PhysAddr, data: [u8; N]) -> Option<Result<(), Fault>> {
        Self::store(self, at, data)
    }
}

fn is_graphics_memory(at: PhysAddr) -> bool {
    at.0.checked_sub(GRAPHICS_MEMORY)
        .is_some_and(|offset| (offset as usize) < GRAPHICS_MEMORY_SIZE)
}

pub(crate) fn check_alignment(at: PhysAddr, size: usize) -> Result<(), Fault> {
    if (at.0 as usize).is_multiple_of(size) {
        Ok(())
    } else {
        Err(Fault::Unaligned(at))
    }
}
