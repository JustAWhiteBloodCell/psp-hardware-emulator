use super::image::PAGE_DATA_SIZE;

/// The bits of a word whose number has 1 in bit 0, 1, 2, 3 or 4.
const HALVES: [u32; 5] = [
    0xAAAA_AAAA,
    0xCCCC_CCCC,
    0xF0F0_F0F0,
    0xFF00_FF00,
    0xFFFF_0000,
];
const INDEX_BITS: u32 = 12;
/// The first pair of ECC bits is for this bit of the index.
const FIRST_INDEX_BIT: u32 = 3;

/// The spare bytes 0 to 3 for the data of a page. See docs/hardware/nand.md#ecc.
pub(super) fn page_ecc(data: &[u8]) -> [u8; 4] {
    debug_assert_eq!(data.len(), PAGE_DATA_SIZE);
    let (total, ones) = parities(data);
    let mut ecc = 0;
    for pair in 0..INDEX_BITS {
        let one = ones >> ((pair + FIRST_INDEX_BIT) % INDEX_BITS) & 1;
        ecc |= (one << 1 | one ^ total) << (pair * 2);
    }
    ecc.to_le_bytes()
}

/// The parity of all data bits. Then bit N is the parity of those with 1 in bit N of their index.
fn parities(data: &[u8]) -> (u32, u32) {
    let (words, _) = data.as_chunks();
    let (mut all_words, mut ones) = (0, 0);
    for (number, word) in (0..).zip(words) {
        let word = u32::from_le_bytes(*word);
        all_words ^= word;
        ones ^= parity(word) * (number << 5);
    }
    for (bit, half) in HALVES.iter().enumerate() {
        ones ^= parity(all_words & half) << bit;
    }
    (parity(all_words), ones)
}

fn parity(word: u32) -> u32 {
    word.count_ones() & 1
}
