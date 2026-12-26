//! The parts that the files of our two recorders have in common.

pub const NOT_COMPLETE: &str = "the file is not complete";

/// Moves `rest` to the byte after this part.
pub fn take<'a>(rest: &mut &'a [u8], size: usize) -> Result<&'a [u8], String> {
    let (part, after) = rest.split_at_checked(size).ok_or(NOT_COMPLETE)?;
    *rest = after;
    Ok(part)
}

pub fn words(bytes: &[u8]) -> Vec<u32> {
    let words = bytes.as_chunks().0.iter();
    words.map(|&word| u32::from_le_bytes(word)).collect()
}

/// The CRC-32 of zlib.
pub fn checksum(bytes: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|index| {
        (0..8).fold(index as u32, |value, _| {
            value >> 1 ^ if value & 1 == 1 { 0xEDB8_8320 } else { 0 }
        })
    });
    !bytes.iter().fold(u32::MAX, |sum, &byte| {
        sum >> 8 ^ table[usize::from(sum as u8 ^ byte)]
    })
}
