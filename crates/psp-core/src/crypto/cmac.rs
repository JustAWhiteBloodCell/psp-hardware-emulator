use super::aes::Block;

pub fn cmac(_key: &Block, _data: &[u8]) -> Block {
    [0; 16]
}
