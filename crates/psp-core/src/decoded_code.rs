//! Decoded instructions of the main RAM. This is a cache of the host, and not hardware.
//! See docs/design.md#decoded-code

use crate::cpu::Decoded;

const PAGE_BITS: usize = 12;
const PAGE_WORDS: usize = 1 << PAGE_BITS >> 2;
/// The pages with decoded code. The host needs 8 bytes for each instruction, thus 4 MiB.
const SLOTS: usize = 512;
const NO_SLOT: u16 = u16::MAX;

/// The offsets are bytes from the start of the main RAM.
#[derive(Default)]
pub(crate) struct DecodedCode {
    /// The slot of each page of the main RAM. A memory without decoded code has no pages.
    slots: Vec<u16>,
    /// The page of each slot.
    pages: Vec<u16>,
    entries: Vec<Decoded>,
    /// The slot that the next new page gets.
    next: usize,
}

impl DecodedCode {
    /// Allocates all memory now, because a step must not allocate.
    pub fn new(ram_size: usize) -> Self {
        Self {
            slots: vec![NO_SLOT; ram_size >> PAGE_BITS],
            pages: vec![0; SLOTS],
            entries: vec![Decoded::default(); SLOTS * PAGE_WORDS],
            next: 0,
        }
    }

    /// Without an entry, this is `Operation::NotDecoded`.
    pub fn get(&self, offset: usize) -> Decoded {
        self.entry(offset)
            .and_then(|entry| self.entries.get(entry))
            .copied()
            .unwrap_or_default()
    }

    /// The number of the first entry in the page of this offset.
    pub fn first_entry(&self, offset: usize) -> Option<usize> {
        self.entry(offset & !((1 << PAGE_BITS) - 1))
    }

    /// It has the same value again after `SLOTS` new pages.
    #[inline]
    pub fn next_slot(&self) -> usize {
        self.next
    }

    #[inline]
    pub fn at(&self, entry: usize) -> Decoded {
        self.entries.get(entry).copied().unwrap_or_default()
    }

    /// Keeps an instruction. If its page has no slot, it gets the oldest one.
    #[cold]
    pub fn keep(&mut self, offset: usize, instruction: Decoded) {
        if self.entry(offset).is_none() {
            self.take_slot(offset >> PAGE_BITS);
        }
        if let Some(entry) = self.entry(offset) {
            self.entries[entry] = instruction;
        }
    }

    /// A store changes at most the word at this offset.
    pub fn forget_word(&mut self, offset: usize) {
        if let Some(entry) = self.entry(offset) {
            self.entries[entry] = Decoded::default();
        }
    }

    /// Something can change these bytes, so their pages lose their slots.
    pub fn forget(&mut self, offset: usize, size: usize) {
        let end = (offset + size).div_ceil(1 << PAGE_BITS);
        let slots = self.slots.get_mut(offset >> PAGE_BITS..end);
        slots.into_iter().flatten().for_each(|slot| *slot = NO_SLOT);
    }

    pub fn forget_all(&mut self) {
        self.slots.fill(NO_SLOT);
    }

    fn entry(&self, offset: usize) -> Option<usize> {
        let slot = *self.slots.get(offset >> PAGE_BITS)?;
        let word = offset >> 2 & (PAGE_WORDS - 1);
        (slot != NO_SLOT).then_some(usize::from(slot) * PAGE_WORDS + word)
    }

    fn take_slot(&mut self, page: usize) {
        if page >= self.slots.len() {
            return;
        }
        let slot = self.next;
        self.next = (slot + 1) % SLOTS;
        // The old page can have a different slot now.
        let old = usize::from(self.pages[slot]);
        if usize::from(self.slots[old]) == slot {
            self.slots[old] = NO_SLOT;
        }
        self.pages[slot] = page as u16;
        self.slots[page] = slot as u16;
        self.entries[slot * PAGE_WORDS..][..PAGE_WORDS].fill(Decoded::default());
    }
}
