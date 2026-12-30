mod ranges;

pub(crate) use ranges::Translation;

use crate::{
    address::PhysAddr,
    closed_memory::{Closed, NewerData},
    cpu::{Decoded, FastMemory, Instruction},
    decoded_code::{DecodedCode, NO_PLACE},
    fault::Fault,
    saved_state::{SectionId, StateError, StateFile},
    scanout::Framebuffer,
};
use std::{cell::RefCell, ops::Range, rc::Rc};

pub use crate::decoded_code::RemovedCode;
/// The mark of a page without decoded code. See `Memory::main_ram`
pub const NO_CODE: u16 = NO_PLACE;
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

/// Where machine code finds the main RAM.
#[derive(Clone, Copy, Debug)]
pub struct MainRam {
    pub bytes: *mut u8,
    pub size: usize,
    /// One mark for each page of 4 KiB. If it is not `NO_CODE`, only `store` can write to the page.
    pub places: *const u16,
    pub pages: usize,
}

/// All RAM and the boot ROM. See docs/hardware/memory.md.
pub struct Memory {
    regions: Vec<Region>,
    /// It must agree with the first region. See docs/design.md#decoded-code
    decoded: DecodedCode,
    /// The data of the graphics memory, if a different part has newer data.
    closed: Option<Closed>,
    openings: u64,
    /// The state of the registers has it, so the state of the memory does not.
    translation: Rc<Translation>,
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
            translation: Rc::default(),
        }
    }

    /// One area of the graphics memory, with its data.
    pub(crate) fn one_area(base: u32, data: Vec<u8>) -> Self {
        let region = Region {
            name: "graphics memory",
            base,
            data,
            writable: true,
        };
        Self {
            regions: vec![region],
            decoded: DecodedCode::default(),
            closed: None,
            openings: 0,
            translation: Rc::default(),
        }
    }

    pub(crate) fn into_area(self) -> Vec<u8> {
        let data = self.regions.into_iter().map(|region| region.data);
        data.flatten().collect()
    }

    fn graphics_data(&mut self) -> Option<&mut Vec<u8>> {
        let mut regions = self.regions.iter_mut();
        let region = regions.find(|region| region.base == GRAPHICS_MEMORY)?;
        Some(&mut region.data)
    }

    /// The part has newer data for these areas of the graphics memory. The areas must have no common
    /// byte. The next access to an area by a different part gets that data first. See
    /// docs/design.md#closed-graphics-memory
    pub fn close(
        &mut self,
        areas: impl IntoIterator<Item = Range<u64>>,
        part: Rc<RefCell<dyn NewerData>>,
    ) {
        if self.closed.is_none()
            && let Some(data) = self.graphics_data()
        {
            let data = std::mem::take(data);
            self.closed = Some(Closed::new(GRAPHICS_MEMORY, data, areas, part));
        }
    }

    /// Opens the graphics memory for the part with the newer data. An area gets its old bytes, if
    /// there was no access to it.
    pub fn uncover(&mut self) -> Result<(), Fault> {
        let Some(closed) = self.closed.take() else {
            return Ok(());
        };
        self.openings += closed.openings();
        let new = closed.uncover()?;
        if let Some(data) = self.graphics_data() {
            *data = new;
        }
        Ok(())
    }

    /// Asks the part with the newer data to show a picture. An open memory gives `false`. See
    /// docs/design.md#screen-image
    pub fn show(&self, picture: &Framebuffer) -> Result<bool, Fault> {
        let closed = self.closed.as_ref();
        closed.map_or(Ok(false), |closed| closed.show(picture))
    }

    /// How many times an access needed the newer data of an area. This is not state of the console.
    pub fn openings(&self) -> u64 {
        self.openings + self.closed.as_ref().map_or(0, Closed::openings)
    }

    /// The bytes in the closed graphics memory, with the newer data. The result is nothing if the
    /// memory is not closed, or if the address is in a different region.
    #[cold]
    pub(crate) fn open_at(
        &mut self,
        at: PhysAddr,
        size: usize,
    ) -> Result<Option<&mut [u8]>, Fault> {
        let Some(closed) = self.closed.as_mut().filter(|_| is_graphics_memory(at)) else {
            return Ok(None);
        };
        let addresses = in_graphics_memory(at, size)?;
        closed.open(&addresses)?;
        if closed.has_areas() {
            let closed = self.closed.as_mut();
            return Ok(closed.map(|closed| closed.slice_mut(&addresses)));
        }
        self.uncover()?;
        let start = (at.0 - GRAPHICS_MEMORY) as usize;
        let data = self.graphics_data();
        Ok(data.map(|data| &mut data[start..start + size]))
    }

    /// The data of the closed graphics memory.
    #[cold]
    fn closed_slice(&self, at: PhysAddr, size: usize) -> Result<&[u8], Fault> {
        match &self.closed {
            Some(closed) if is_graphics_memory(at) => closed.slice(in_graphics_memory(at, size)?),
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
            translation: Rc::default(),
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

    /// The places of the main RAM and of the marks of its pages. A pointer is correct until the next
    /// use of this memory. See docs/jit.md#pointers-to-the-main-ram
    pub fn main_ram(&mut self) -> Option<MainRam> {
        let bytes = &mut self.regions.get_mut(FIRST)?.data;
        let places = self.decoded.places();
        Some(MainRam {
            bytes: bytes.as_mut_ptr(),
            size: bytes.len(),
            places: places.as_ptr(),
            pages: places.len(),
        })
    }

    /// Tells that these instructions have machine code. They must be in one page of the main RAM, and
    /// `offset` is from its start.
    pub fn keep_machine_code(&mut self, offset: usize, instructions: usize) {
        // This gives a place to the page.
        if self.decoded(PhysAddr(MAIN_RAM + offset as u32)).is_some() {
            self.decoded.keep_machine_code(offset, instructions);
        }
    }

    /// Machine code must not run while this is true. See `take_removed_code`.
    pub fn has_removed_code(&self) -> bool {
        self.decoded.has_removed_code()
    }

    pub fn take_removed_code(&mut self) -> RemovedCode {
        self.decoded.take_removed_code()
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
        if let Some(stored) = self.store(at, data) {
            return stored;
        }
        let place = self.open_at(at, N)?.ok_or(Fault::Unmapped(at))?;
        place.copy_from_slice(&data);
        Ok(())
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
        let mut regions = self.regions.iter().enumerate();
        let found = regions.find_map(|(number, region)| Some((number, region.offset(at, size)?)));
        let Some((number, start)) = found else {
            return self.open_at(at, size)?.ok_or(Fault::Unmapped(at));
        };
        let region = &mut self.regions[number];
        if !region.writable {
            return Err(Fault::ReadOnly(at));
        }
        if number == FIRST {
            self.decoded.forget(start, size);
        }
        Ok(&mut region.data[start..][..size])
    }

    /// Tells if a program can read the boot ROM.
    pub fn has_boot_rom(&self) -> bool {
        self.regions.iter().any(|region| !region.writable)
    }

    /// The boot ROM is not in the state, because it is a file of the user.
    pub fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        self.open_at(PhysAddr(GRAPHICS_MEMORY), GRAPHICS_MEMORY_SIZE)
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

/// The addresses of an access, if all of them are in the graphics memory.
fn in_graphics_memory(at: PhysAddr, size: usize) -> Result<Range<u64>, Fault> {
    let start = u64::from(at.0);
    let end = start + size as u64;
    if end > u64::from(GRAPHICS_MEMORY) + GRAPHICS_MEMORY_SIZE as u64 {
        return Err(Fault::Unmapped(at));
    }
    Ok(start..end)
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
