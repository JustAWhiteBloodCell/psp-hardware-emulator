//! Decoded instructions of the main RAM. This is a cache of the host, and not hardware.
//! See docs/design.md#decoded-code

use crate::cpu::Decoded;

#[cfg(test)]
mod tests;

const PAGE_BITS: usize = 12;
const PAGE_WORDS: usize = 1 << PAGE_BITS >> 2;
/// The place of a page without decoded code.
pub const NO_PLACE: u16 = u16::MAX;

/// The pages of the main RAM whose machine code is not correct now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemovedCode {
    All,
    Pages(Vec<u16>),
}

/// Which instructions have machine code. A page with machine code always has a place.
struct MachineCode {
    /// One value for each word of the main RAM. The host gives memory only for the used part.
    has_code: Vec<bool>,
    removed: RemovedCode,
}

/// The offsets are bytes from the start of the main RAM.
#[derive(Default)]
pub(crate) struct DecodedCode {
    /// The place of each page of the main RAM. A memory without decoded code has no pages.
    places: Vec<u16>,
    /// The pages with code, in the sequence of their first use.
    entries: Vec<Decoded>,
    /// Nothing, if there was never machine code.
    machine_code: Option<MachineCode>,
}

impl DecodedCode {
    /// All pages of the main RAM can have a place, so no page replaces a different one. This only
    /// reserves the addresses. The host gives the memory of a page at its first use.
    pub fn new(ram_size: usize) -> Self {
        Self {
            places: vec![NO_PLACE; ram_size >> PAGE_BITS],
            entries: Vec::with_capacity(ram_size >> 2),
            machine_code: None,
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
            if self.machine_code.is_some() {
                self.change_instruction(offset >> 2);
            }
        }
    }

    /// Something can change these bytes. The pages keep their places.
    pub fn forget(&mut self, offset: usize, size: usize) {
        let mut words = offset >> 2..(offset + size).div_ceil(4);
        while !words.is_empty() {
            let in_page = words.len().min(PAGE_WORDS - words.start % PAGE_WORDS);
            if let Some(entry) = self.entry(words.start << 2) {
                self.entries[entry..][..in_page].fill(Decoded::default());
                if let Some(code) = &mut self.machine_code {
                    code.change(words.start, in_page);
                }
            }
            words.start += in_page;
        }
    }

    pub fn forget_all(&mut self) {
        self.places.fill(NO_PLACE);
        self.entries.clear();
        if let Some(code) = &mut self.machine_code {
            *code = MachineCode::new(self.places.len());
        }
    }

    pub fn places(&self) -> &Vec<u16> {
        &self.places
    }

    /// The page must have a place, and the instructions must be in this page.
    pub fn keep_machine_code(&mut self, offset: usize, instructions: usize) {
        if self.entry(offset).is_some() {
            let code = self.machine_code();
            code.has_code[offset >> 2..][..instructions].fill(true);
        }
    }

    pub fn has_removed_code(&self) -> bool {
        let code = self.machine_code.as_ref();
        code.is_none_or(|code| !code.removed.is_empty())
    }

    /// A memory that never had machine code gives `All`.
    pub fn take_removed_code(&mut self) -> RemovedCode {
        let removed = &mut self.machine_code().removed;
        std::mem::replace(removed, RemovedCode::Pages(Vec::new()))
    }

    fn machine_code(&mut self) -> &mut MachineCode {
        let pages = self.places.len();
        self.machine_code
            .get_or_insert_with(|| MachineCode::new(pages))
    }

    #[cold]
    fn change_instruction(&mut self, word: usize) {
        if let Some(code) = &mut self.machine_code {
            code.change(word, 1);
        }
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

impl MachineCode {
    fn new(pages: usize) -> Self {
        Self {
            has_code: vec![false; pages * PAGE_WORDS],
            removed: RemovedCode::All,
        }
    }

    /// If one of these words has machine code, all machine code of its page is old. The words must
    /// be in one page.
    fn change(&mut self, word: usize, count: usize) {
        if self.has_code[word..][..count].contains(&true) {
            let page = word / PAGE_WORDS;
            self.has_code[page * PAGE_WORDS..][..PAGE_WORDS].fill(false);
            if let RemovedCode::Pages(removed) = &mut self.removed {
                removed.push(page as u16);
            }
        }
    }
}

impl RemovedCode {
    fn is_empty(&self) -> bool {
        matches!(self, Self::Pages(pages) if pages.is_empty())
    }
}
