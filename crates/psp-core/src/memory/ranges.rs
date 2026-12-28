//! Accesses through the four ranges of the graphics memory. See
//! docs/hardware/graphics-memory.md#second-range

use super::Memory;
use crate::{address::PhysAddr, fault::Fault, graphics_memory::Width};
use std::{borrow::Cow, cell::Cell, ops::Range, rc::Rc};

const START: u32 = 0x0400_0000;
const SECOND_RANGE: u32 = 0x0420_0000;
const END: u32 = 0x0480_0000;

/// The memory and the registers of the graphics memory have a handle to this.
#[derive(Default)]
pub(crate) struct Translation {
    pub width: Cell<Width>,
    /// The first access that started in a range with a different sequence.
    pub first_use: Cell<Option<PhysAddr>>,
}

impl Memory {
    /// The width of the address translation.
    pub fn width(&self) -> Width {
        self.translation.width.get()
    }

    pub(crate) fn translation(&self) -> Rc<Translation> {
        self.translation.clone()
    }

    fn keep_first_use(&self, at: PhysAddr) {
        let first = &self.translation.first_use;
        if first.get().is_none() && Width::has_different_sequence(at) {
            first.set(Some(at));
        }
    }

    /// The bytes that these addresses show, also through the other ranges of the graphics memory.
    /// `slice` does not have these ranges, because we do not know which parts can use them.
    pub fn read_range(&self, at: PhysAddr, size: usize) -> Result<Cow<'_, [u8]>, Fault> {
        if !leaves_first_range(at, size) {
            return self.slice(at, size).map(Cow::Borrowed);
        }
        self.keep_first_use(at);
        let mut bytes = Vec::with_capacity(size);
        for (place, size) in self.parts(at, size)? {
            bytes.extend_from_slice(self.slice(place, size)?);
        }
        Ok(Cow::Owned(bytes))
    }

    /// The opposite of `read_range`.
    pub fn write_range(&mut self, at: PhysAddr, mut data: &[u8]) -> Result<(), Fault> {
        if !leaves_first_range(at, data.len()) {
            self.slice_mut(at, data.len())?.copy_from_slice(data);
            return Ok(());
        }
        self.keep_first_use(at);
        for (place, size) in self.parts(at, data.len())? {
            let (part, rest) = data.split_at(size);
            self.slice_mut(place, size)?.copy_from_slice(part);
            data = rest;
        }
        Ok(())
    }

    /// The bytes of an access with the correct alignment that the usual path does not find. The
    /// result is nothing if there is no memory at this address.
    #[cold]
    pub(crate) fn find_bytes(
        &mut self,
        at: PhysAddr,
        size: usize,
    ) -> Result<Option<&mut [u8]>, Fault> {
        if !leaves_first_range(at, size) {
            return self.open_at(at, size);
        }
        self.keep_first_use(at);
        // The bytes are in one unit, so they are together.
        let place = self.width().place(at).ok_or(Fault::Unmapped(at))?;
        self.slice_mut(place, size).map(Some)
    }

    /// Tells if one of the two areas leaves the first range, and if they show the same byte at a
    /// different distance from their start.
    pub(crate) fn mixes_ranges(
        &self,
        one: PhysAddr,
        other: PhysAddr,
        size: usize,
    ) -> Result<bool, Fault> {
        if !leaves_first_range(one, size) && !leaves_first_range(other, size) {
            return Ok(false);
        }
        // An area outside the graphics memory shares no byte.
        if [one, other].iter().any(|&at| !is_in_ranges(at)) {
            return Ok(false);
        }
        let others = self.parts(other, size)?;
        let mut start = 0;
        Ok(self.parts(one, size)?.into_iter().any(|(place, size)| {
            let mut other_start = 0;
            let is_mixed = others.iter().any(|&(other_place, other_size)| {
                let has_common = have_common_byte(&(place, size), &(other_place, other_size));
                let is_same = u64::from(place.0) + other_start == u64::from(other_place.0) + start;
                other_start += other_size as u64;
                has_common && !is_same
            });
            start += size as u64;
            is_mixed
        }))
    }

    /// The places in the first range, in the sequence of the addresses. Units that are together are
    /// one part.
    fn parts(&self, at: PhysAddr, size: usize) -> Result<Vec<(PhysAddr, usize)>, Fault> {
        let fault = Fault::Unmapped(at);
        if size > END.saturating_sub(at.0) as usize {
            return Err(fault);
        }
        let end = at.0 + size as u32;
        let mut parts: Vec<(PhysAddr, usize)> = Vec::new();
        let mut from = at.0;
        while from < end {
            let next = (from + 1).next_multiple_of(Width::UNIT).min(end);
            let place = self.width().place(PhysAddr(from)).ok_or(fault)?;
            let size = (next - from) as usize;
            match parts.last_mut() {
                Some((start, before)) if start.0 + *before as u32 == place.0 => *before += size,
                _ => parts.push((place, size)),
            }
            from = next;
        }
        Ok(parts)
    }
}

fn is_in_ranges(at: PhysAddr) -> bool {
    (START..END).contains(&at.0)
}

fn leaves_first_range(at: PhysAddr, size: usize) -> bool {
    is_in_ranges(at) && size > SECOND_RANGE.saturating_sub(at.0) as usize
}

fn have_common_byte(one: &(PhysAddr, usize), other: &(PhysAddr, usize)) -> bool {
    let addresses = |&(at, size): &(PhysAddr, usize)| -> Range<u64> {
        let start = u64::from(at.0);
        start..start + size as u64
    };
    crate::closed_memory::have_common_byte(&addresses(one), &addresses(other))
}
