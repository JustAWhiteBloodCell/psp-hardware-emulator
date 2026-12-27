//! Writes the data for the shaders as bytes. See docs/design.md#transformation

/// Adds the numbers of a structure. The shader reads them in this sequence.
pub fn add_words<const N: usize>(bytes: &mut Vec<u8>, words: [u32; N]) {
    bytes.extend_from_slice(words.map(u32::to_ne_bytes).as_flattened());
}

pub fn add_numbers<const N: usize>(bytes: &mut Vec<u8>, numbers: [f32; N]) {
    add_words(bytes, numbers.map(f32::to_bits));
}

#[cfg(test)]
pub mod tests {
    /// The words that the shader reads.
    pub fn words(bytes: &[u8]) -> Vec<u32> {
        let (words, rest) = bytes.as_chunks();
        assert_eq!(rest, [] as [u8; 0]);
        words.iter().copied().map(u32::from_ne_bytes).collect()
    }

    /// The words as floating-point numbers.
    pub fn numbers(bytes: &[u8]) -> Vec<f32> {
        words(bytes).into_iter().map(f32::from_bits).collect()
    }
}
