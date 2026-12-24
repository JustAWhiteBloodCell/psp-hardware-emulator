use super::image::{PAGE_SIZE, PAGES};

/// The new contents of one page, with its spare bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedPage {
    number: u32,
    bytes: [u8; PAGE_SIZE],
}

impl ChangedPage {
    /// Returns `None` if the chip does not have this page.
    #[must_use]
    pub fn new(number: u32, bytes: [u8; PAGE_SIZE]) -> Option<Self> {
        (number < PAGES).then_some(Self { number, bytes })
    }

    pub fn number(&self) -> u32 {
        self.number
    }

    pub fn bytes(&self) -> &[u8; PAGE_SIZE] {
        &self.bytes
    }
}
