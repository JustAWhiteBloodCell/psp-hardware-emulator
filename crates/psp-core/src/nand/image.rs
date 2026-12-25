use crate::saved_state::{Section, StateError, Value};

use super::changes::ChangedPage;
use std::collections::BTreeSet;

pub(super) const PAGE_DATA_SIZE: usize = 512;
/// The data of a page and its 16 spare bytes.
pub const PAGE_SIZE: usize = PAGE_DATA_SIZE + 16;
pub const BLOCK_PAGES: u32 = 32;
pub const PAGES: u32 = 2048 * BLOCK_PAGES;
pub const IMAGE_SIZE: usize = PAGES as usize * PAGE_SIZE;

/// The contents of a 32 MiB chip. Each page has its data and then its spare bytes.
pub struct NandImage {
    bytes: Vec<u8>,
    /// The pages that are different from the file of the user.
    changed: BTreeSet<u32>,
    write_count: u64,
}

impl NandImage {
    /// Returns `None` if the size is not `IMAGE_SIZE`.
    pub fn new(bytes: Vec<u8>) -> Option<Self> {
        (bytes.len() == IMAGE_SIZE).then_some(Self {
            bytes,
            changed: BTreeSet::new(),
            write_count: 0,
        })
    }

    pub(super) fn page(&self, number: u32) -> &[u8] {
        &self.bytes[number as usize * PAGE_SIZE..][..PAGE_SIZE]
    }

    /// The new contents of the changed pages. The page numbers increase.
    pub(super) fn changes(&self) -> Vec<ChangedPage> {
        self.changes_of(&self.changed)
    }

    pub(super) fn write_count(&self) -> u64 {
        self.write_count
    }

    fn changes_of(&self, numbers: &BTreeSet<u32>) -> Vec<ChangedPage> {
        let page = |&number: &u32| {
            let bytes = self.page(number).first_chunk()?;
            ChangedPage::new(number, *bytes)
        };
        numbers.iter().filter_map(page).collect()
    }

    fn cells(&mut self, number: u32) -> &mut [u8] {
        &mut self.bytes[number as usize * PAGE_SIZE..][..PAGE_SIZE]
    }

    /// Continues with the changes of an earlier run.
    pub(super) fn apply(&mut self, changes: &[ChangedPage]) {
        for change in changes {
            self.replace(change.number(), change.bytes());
        }
    }

    /// The IPL erases many empty blocks, so a page with equal bytes is not a change.
    fn replace(&mut self, number: u32, page: &[u8; PAGE_SIZE]) {
        let cells = self.cells(number);
        if cells != page {
            cells.copy_from_slice(page);
            self.changed.insert(number);
            self.write_count += 1;
        }
    }

    /// A write can change a bit from 1 to 0 only. See docs/hardware/nand.md#write-with-dma
    pub(super) fn program(&mut self, number: u32, page: &[u8; PAGE_SIZE]) {
        let mut result = *page;
        for (byte, cell) in result.iter_mut().zip(self.page(number)) {
            *byte &= cell;
        }
        self.replace(number, &result);
    }

    pub(super) fn erase_block(&mut self, first_page: u32) {
        for number in first_page..first_page + BLOCK_PAGES {
            self.replace(number, &[0xFF; PAGE_SIZE]);
        }
    }

    pub(super) fn spare(&self, number: u32) -> &[u8] {
        &self.page(number)[PAGE_DATA_SIZE..]
    }
}

impl Value for NandImage {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            // The file of the user is not in the state.
            bytes: _,
            changed,
            // Only the program uses it.
            write_count: _,
        } = self;
        let old = std::mem::take(changed);
        let mut pages = self.changes_of(&old);
        section.list(&mut pages, PAGES as usize)?;
        for page in &pages {
            self.changed.insert(page.number());
            self.cells(page.number()).copy_from_slice(page.bytes());
        }
        let has_all = old.is_subset(&self.changed);
        section.check(
            has_all,
            "the image has changes that the state does not have",
        )
    }
}
