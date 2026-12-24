//! SHA-1 from FIPS 180.

const CHUNK_SIZE: usize = 64;

pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut state = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    let (chunks, end) = data.as_chunks::<CHUNK_SIZE>();
    for chunk in chunks {
        add_chunk(&mut state, chunk);
    }
    for chunk in padding(end, data.len()).as_chunks().0 {
        add_chunk(&mut state, chunk);
    }
    let mut hash = [0; 20];
    for (bytes, word) in hash.as_chunks_mut().0.iter_mut().zip(state) {
        *bytes = word.to_be_bytes();
    }
    hash
}

/// Add a 1 bit, zeros and the size in bits.
fn padding(end: &[u8], size: usize) -> Vec<u8> {
    let mut data = end.to_vec();
    data.push(0x80);
    while data.len() % CHUNK_SIZE != CHUNK_SIZE - 8 {
        data.push(0);
    }
    data.extend((size as u64 * 8).to_be_bytes());
    data
}

fn add_chunk(state: &mut [u32; 5], chunk: &[u8; CHUNK_SIZE]) {
    let mut words = [0; 80];
    for (word, bytes) in words.iter_mut().zip(chunk.as_chunks().0) {
        *word = u32::from_be_bytes(*bytes);
    }
    for i in 16..80 {
        words[i] = (words[i - 3] ^ words[i - 8] ^ words[i - 14] ^ words[i - 16]).rotate_left(1);
    }

    let [mut a, mut b, mut c, mut d, mut e] = *state;
    for (i, word) in words.into_iter().enumerate() {
        let (mixed, constant) = match i / 20 {
            0 => (b & c | !b & d, 0x5A82_7999),
            1 => (b ^ c ^ d, 0x6ED9_EBA1),
            2 => (b & c | b & d | c & d, 0x8F1B_BCDC),
            _ => (b ^ c ^ d, 0xCA62_C1D6u32),
        };
        let next = (a.rotate_left(5))
            .wrapping_add(mixed)
            .wrapping_add(e)
            .wrapping_add(constant)
            .wrapping_add(word);
        (a, b, c, d, e) = (next, a, b.rotate_left(30), c, d);
    }
    for (old, new) in state.iter_mut().zip([a, b, c, d, e]) {
        *old = old.wrapping_add(new);
    }
}
