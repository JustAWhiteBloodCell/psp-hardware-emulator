//! Decoded instructions of the main RAM. This is a cache of the host, and not hardware.
//! See docs/design.md#decoded-code

use crate::cpu::Decoded;

#[cfg(test)]
mod tests;

const PAGE_BITS: usize = 12;
const PAGE_WORDS: usize = 1 << PAGE_BITS >> 2;
/// The place of a page without decoded code.
const NO_PLACE: u16 = u16::MAX;

/// The offsets are bytes from the start of the main RAM.
#[derive(Default)]
pub(crate) struct DecodedCode {
    /// The place of each page of the main RAM. A memory without decoded code has no pages.
    places: Vec<u16>,
    /// The pages with code, in the sequence of their first use.
    entries: Vec<Decoded>,
}

impl DecodedCode {
    /// All pages of the main RAM can have a place, so no page replaces a different one. This only
    /// reserves the addresses. The host gives the memory of a page at its first use.
    pub fn new(ram_size: usize) -> Self {
        Self {
            places: vec![NO_PLACE; ram_size >> PAGE_BITS],
            entries: Vec::with_capacity(ram_size >> 2),
        }
    }

    /// Without an entry, this is `Operation::NotDecoded`.
    pub fn get(&self, offset: usize) -> Decoded {
        self.entry(offset)
            .map_or_else(Decoded::default, |entry| self.at(entry))
    }

    /// The number of the first entry in the page of this offset. It changes only in `forget_all`.
    pub fn first_entry(&self, offset: usize) -> Option<usize> {
        self.entry(offset & !((1 << PAGE_BITS) - 1))
    }

    #[inline]
    pub fn at(&self, entry: usize) -> Decoded {
        self.entries.get(entry).copied().unwrap_or_default()
    }

    /// Keeps an instruction. Its page gets a place at the first one.
    #[cold]
    pub fn keep(&mut self, offset: usize, instruction: Decoded) {
        if self.entry(offset).is_none() {
            self.add_page(offset >> PAGE_BITS);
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

    /// Something can change these bytes. The pages keep their places.
    pub fn forget(&mut self, offset: usize, size: usize) {
        let mut words = offset >> 2..(offset + size).div_ceil(4);
        while !words.is_empty() {
            let in_page = words.len().min(PAGE_WORDS - words.start % PAGE_WORDS);
            if let Some(entry) = self.entry(words.start << 2) {
                self.entries[entry..][..in_page].fill(Decoded::default());
            }
            words.start += in_page;
        }
    }

    pub fn forget_all(&mut self) {
        self.places.fill(NO_PLACE);
        self.entries.clear();
    }

    fn entry(&self, offset: usize) -> Option<usize> {
        let place = *self.places.get(offset >> PAGE_BITS)?;
        let word = offset >> 2 & (PAGE_WORDS - 1);
        (place != NO_PLACE).then_some(usize::from(place) * PAGE_WORDS + word)
    }

    fn add_page(&mut self, page: usize) {
        if let Some(place) = self.places.get_mut(page) {
            let start = self.entries.len();
            *place = (start / PAGE_WORDS) as u16;
            self.entries.resize(start + PAGE_WORDS, Decoded::default());
        }
    }
}
