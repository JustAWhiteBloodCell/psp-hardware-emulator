pub const BLOCK_SIZE: usize = 16;
pub type Block = [u8; BLOCK_SIZE];

pub struct Aes128;

impl Aes128 {
    pub fn new(_key: &Block) -> Self {
        Self
    }

    pub fn encrypt(&self, block: Block) -> Block {
        block
    }

    pub fn decrypt(&self, block: Block) -> Block {
        block
    }
}
