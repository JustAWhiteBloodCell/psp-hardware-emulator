//! The places from which one block continues directly in the next one.

use std::cell::Cell;

const GROUP: usize = 1024;

/// The address of the next code. The machine code reads it before each jump, so it stays at the same
/// place in the memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link(u64);

/// All links have the code that goes back to the emulator, or a block.
pub struct Links {
    groups: Vec<Box<[Cell<*const u8>]>>,
    used: usize,
    back: *const u8,
}

impl Links {
    pub fn new(back: *const u8) -> Self {
        Self {
            groups: Vec::new(),
            used: GROUP,
            back,
        }
    }

    pub fn add(&mut self) -> Link {
        if self.used == GROUP {
            let group = (0..GROUP).map(|_| Cell::new(self.back)).collect();
            self.groups.push(group);
            self.used = 0;
        }
        let place = self.groups.last().map(|group| &raw const group[self.used]);
        self.used += 1;
        Link(place.map_or(0, |place| place.expose_provenance() as u64))
    }

    pub fn connect(&self, link: Link, code: *const u8) {
        if let Some(cell) = self.cell(link) {
            cell.set(code);
        }
    }

    pub fn disconnect(&self, link: Link) {
        self.connect(link, self.back);
    }

    /// Most links are in the last groups. Only the first use of a link needs this.
    fn cell(&self, link: Link) -> Option<&Cell<*const u8>> {
        self.groups.iter().rev().find_map(|group| {
            let first = group.as_ptr().addr() as u64;
            let index = link.0.checked_sub(first)? as usize / size_of::<Cell<*const u8>>();
            group.get(index)
        })
    }
}

impl Link {
    pub fn address(self) -> u64 {
        self.0
    }

    pub fn from_exit(exit: u64) -> Self {
        Self(exit)
    }
}
