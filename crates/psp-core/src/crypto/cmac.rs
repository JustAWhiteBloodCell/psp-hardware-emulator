//! AES-CMAC from RFC 4493.

use super::aes::{Aes128, BLOCK_SIZE, Block};

pub fn cmac(key: &Block, data: &[u8]) -> Block {
    let aes = Aes128::new(key);
    let full_key = next_subkey(aes.encrypt([0; BLOCK_SIZE]));
    let blocks = data.len().div_ceil(BLOCK_SIZE).max(1);
    let (start, end) = data.split_at((blocks - 1) * BLOCK_SIZE);

    let mut last = [0; BLOCK_SIZE];
    last[..end.len()].copy_from_slice(end);
    let subkey = if end.len() == BLOCK_SIZE {
        full_key
    } else {
        last[end.len()] = 0x80;
        next_subkey(full_key)
    };

    let mut sum = [0; BLOCK_SIZE];
    for block in start.as_chunks().0 {
        sum = aes.encrypt(xor(sum, *block));
    }
    aes.encrypt(xor(xor(sum, last), subkey))
}

pub fn xor(a: Block, b: Block) -> Block {
    std::array::from_fn(|i| a[i] ^ b[i])
}

fn next_subkey(key: Block) -> Block {
    let value = u128::from_be_bytes(key);
    let reduction = if value >> 127 == 0 { 0 } else { 0x87 };
    (value << 1 ^ reduction).to_be_bytes()
}
