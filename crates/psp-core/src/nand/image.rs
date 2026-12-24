const PAGE_DATA_SIZE: usize = 512;
/// The data of a page and its 16 spare bytes.
pub const PAGE_SIZE: usize = PAGE_DATA_SIZE + 16;
pub const PAGES: u32 = 2048 * 32;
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

    pub(super) fn spare(&self, number: u32) -> &[u8] {
        &self.page(number)[PAGE_DATA_SIZE..]
    }
}
