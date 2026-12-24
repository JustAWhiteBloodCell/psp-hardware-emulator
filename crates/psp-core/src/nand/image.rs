pub(super) const PAGE_DATA_SIZE: usize = 512;
/// The data of a page and its 16 spare bytes.
pub const PAGE_SIZE: usize = PAGE_DATA_SIZE + 16;
pub const BLOCK_PAGES: u32 = 32;
pub const PAGES: u32 = 2048 * BLOCK_PAGES;
pub const IMAGE_SIZE: usize = PAGES as usize * PAGE_SIZE;

/// The contents of a 32 MiB chip. Each page has its data and then its spare bytes.
pub struct NandImage(Vec<u8>);

impl NandImage {
    /// Returns `None` if the size is not `IMAGE_SIZE`.
    pub fn new(bytes: Vec<u8>) -> Option<Self> {
        (bytes.len() == IMAGE_SIZE).then_some(Self(bytes))
    }

    pub(super) fn page(&self, number: u32) -> &[u8] {
        &self.0[number as usize * PAGE_SIZE..][..PAGE_SIZE]
    }

    /// A write can change a bit from 1 to 0 only. See docs/hardware/nand.md#write-with-dma
    pub(super) fn program(&mut self, number: u32, page: &[u8; PAGE_SIZE]) {
        let cells = &mut self.0[number as usize * PAGE_SIZE..][..PAGE_SIZE];
        for (cell, byte) in cells.iter_mut().zip(page) {
            *cell &= byte;
        }
    }

    pub(super) fn erase_block(&mut self, first_page: u32) {
        let block_size = BLOCK_PAGES as usize * PAGE_SIZE;
        self.0[first_page as usize * PAGE_SIZE..][..block_size].fill(0xFF);
    }

    pub(super) fn spare(&self, number: u32) -> &[u8] {
        &self.page(number)[PAGE_DATA_SIZE..]
    }
}
