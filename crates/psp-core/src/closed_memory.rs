//! The graphics memory while a different part has newer data. See
//! docs/design.md#closed-graphics-memory

use crate::{fault::Fault, memory::Memory, scanout::Framebuffer};
use std::{
    cell::{OnceCell, RefCell},
    ops::Range,
    rc::Rc,
};

/// A part that has newer data for the graphics memory, and for no other region.
pub trait NewerData {
    /// Writes the data of one area. The memory has only this area.
    fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault>;

    /// Shows a picture without the memory. If the result is `false`, nothing changed.
    fn show(&mut self, _: &Framebuffer) -> Result<bool, Fault> {
        Ok(false)
    }
}

/// The bytes are not in the memory, so an access cannot find old ones by accident.
pub struct Closed {
    /// The address of the first byte.
    base: u64,
    /// The bytes of the areas are old.
    bytes: Vec<u8>,
    /// They have no common byte.
    areas: Vec<Area>,
    joined: OnceCell<Box<Joined>>,
    openings: u64,
    part: Rc<RefCell<dyn NewerData>>,
}

/// The part has newer data for these addresses.
struct Area {
    addresses: Range<u64>,
    /// Exists after the first read without a change of the memory.
    new: OnceCell<Result<Vec<u8>, Fault>>,
}

/// The bytes of a read that needs more than one area, or the bytes beside an area. The next read
/// of this type is in `next`.
struct Joined {
    addresses: Range<u64>,
    bytes: Vec<u8>,
    next: OnceCell<Box<Self>>,
}

impl Closed {
    /// The areas must be in the memory, and they must have no common byte.
    pub fn new(
        base: u32,
        bytes: Vec<u8>,
        areas: impl IntoIterator<Item = Range<u64>>,
        part: Rc<RefCell<dyn NewerData>>,
    ) -> Self {
        let areas = areas.into_iter().map(|addresses| Area {
            addresses,
            new: OnceCell::new(),
        });
        Self {
            base: base.into(),
            bytes,
            areas: areas.collect(),
            joined: OnceCell::new(),
            openings: 0,
            part,
        }
    }

    /// The newest bytes. The addresses must be in the memory.
    pub fn slice(&self, addresses: Range<u64>) -> Result<&[u8], Fault> {
        let (first, second) = {
            let mut touched = self.touched(&addresses);
            (touched.next(), touched.next())
        };
        match (first, second) {
            (None, _) => Ok(&self.bytes[places(self.base, &addresses)]),
            (Some(area), None) if contains(&area.addresses, &addresses) => {
                Ok(&self.new_bytes(area)?[places(area.addresses.start, &addresses)])
            }
            _ => self.join(addresses),
        }
    }

    /// Writes the new bytes of these addresses into the memory. The next access can then change them.
    pub fn open(&mut self, addresses: &Range<u64>) -> Result<(), Fault> {
        while let Some(at) = self.areas.iter().position(|area| area.touches(addresses)) {
            self.new_bytes(&self.areas[at])?;
            let area = self.areas.swap_remove(at);
            self.keep(area)?;
        }
        self.joined.take();
        Ok(())
    }

    /// The bytes after `open`.
    pub fn slice_mut(&mut self, addresses: &Range<u64>) -> &mut [u8] {
        &mut self.bytes[places(self.base, addresses)]
    }

    /// The newest bytes that the memory can have without a write-back.
    pub fn uncover(mut self) -> Result<Vec<u8>, Fault> {
        for area in std::mem::take(&mut self.areas) {
            self.keep(area)?;
        }
        Ok(self.bytes)
    }

    /// Asks the part to show a picture. This opens no area.
    pub fn show(&self, picture: &Framebuffer) -> Result<bool, Fault> {
        self.part.borrow_mut().show(picture)
    }

    pub fn has_areas(&self) -> bool {
        !self.areas.is_empty()
    }

    /// How many areas an access opened.
    pub fn openings(&self) -> u64 {
        let open = self.areas.iter().filter(|area| area.new.get().is_some());
        self.openings + open.count() as u64
    }

    fn touched(&self, addresses: &Range<u64>) -> impl Iterator<Item = &Area> {
        let areas = self.areas.iter();
        areas.filter(|area| area.touches(addresses))
    }

    fn new_bytes<'a>(&self, area: &'a Area) -> Result<&'a [u8], Fault> {
        let new = area.new.get_or_init(|| {
            let Range { start, .. } = area.addresses;
            let old = self.bytes[places(self.base, &area.addresses)].to_vec();
            let mut memory = Memory::one_area(start as u32, old);
            let mut part = self.part.borrow_mut();
            part.write_back(&area.addresses, &mut memory)?;
            Ok(memory.into_area())
        });
        new.as_deref().map_err(|&fault| fault)
    }

    /// An area without new bytes keeps the old ones.
    fn keep(&mut self, area: Area) -> Result<(), Fault> {
        if let Some(new) = area.new.into_inner() {
            self.openings += 1;
            self.slice_mut(&area.addresses).copy_from_slice(&new?);
        }
        Ok(())
    }

    fn join(&self, addresses: Range<u64>) -> Result<&[u8], Fault> {
        let mut place = &self.joined;
        while let Some(joined) = place.get() {
            if joined.addresses == addresses {
                return Ok(&joined.bytes);
            }
            place = &joined.next;
        }
        let mut bytes = self.bytes[places(self.base, &addresses)].to_vec();
        for area in self.touched(&addresses) {
            let new = self.new_bytes(area)?;
            let start = area.addresses.start.max(addresses.start);
            let common = start..area.addresses.end.min(addresses.end);
            bytes[places(addresses.start, &common)]
                .copy_from_slice(&new[places(area.addresses.start, &common)]);
        }
        let joined = place.get_or_init(|| {
            Box::new(Joined {
                addresses,
                bytes,
                next: OnceCell::new(),
            })
        });
        Ok(&joined.bytes)
    }
}

impl Area {
    fn touches(&self, addresses: &Range<u64>) -> bool {
        have_common_byte(&self.addresses, addresses)
    }
}

/// An area without bytes has no common byte with a different one.
pub fn have_common_byte(one: &Range<u64>, other: &Range<u64>) -> bool {
    one.start.max(other.start) < one.end.min(other.end)
}

pub(crate) fn contains(outer: &Range<u64>, inner: &Range<u64>) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// The places of the addresses in bytes that start at `base`.
fn places(base: u64, addresses: &Range<u64>) -> Range<usize> {
    (addresses.start - base) as usize..(addresses.end - base) as usize
}
