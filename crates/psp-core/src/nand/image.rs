pub const PAGE_SIZE: usize = 512 + 16;
pub const IMAGE_SIZE: usize = 2048 * 32 * PAGE_SIZE;

pub struct NandImage;

impl NandImage {
    pub fn new(_bytes: Vec<u8>) -> Option<Self> {
        Some(Self)
    }
}
