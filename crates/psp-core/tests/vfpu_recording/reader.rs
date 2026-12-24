//! Reads the file of the recorder. See tools/vfpu_record/README.md#file-format

use crate::operands::{Kind, operand};

pub const MOST_OPERANDS: usize = 32;

#[derive(Debug, PartialEq, Eq)]
pub enum Operands {
    Calculated { kind: Kind, base: u32, step: u32 },
    Stored(Vec<u32>),
}

/// Many calculations with one instruction.
#[derive(Debug, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub instruction: u32,
    pub operands: Operands,
    pub count: usize,
    pub input_count: usize,
    pub output_count: usize,
    /// S, T and D.
    pub prefixes: [u32; 3],
    pub condition: u32,
    pub results: Vec<u32>,
}

impl Section {
    /// The recorder used 0 for the other operands.
    pub fn operands(&self, index: usize) -> [u32; MOST_OPERANDS] {
        let mut operands = [0; MOST_OPERANDS];
        for (lane, value) in operands[..self.input_count].iter_mut().enumerate() {
            let number = index * self.input_count + lane;
            *value = match &self.operands {
                &Operands::Calculated { kind, base, step } => {
                    operand(kind, base, step, number as u32)
                }
                Operands::Stored(values) => values[number],
            };
        }
        operands
    }

    pub fn results(&self, index: usize) -> &[u32] {
        &self.results[index * self.output_count..][..self.output_count]
    }
}

const MAGIC: &[u8] = b"VFPUREC\0\x01\0\0\0";
/// The magic number, the version and the firmware.
const START_SIZE: usize = 16;
const NAME_SIZE: usize = 16;
const HEADER_WORDS: usize = 11;
const STORED_OPERANDS: u32 = 3;
const NOT_COMPLETE: &str = "the file is not complete";

/// A file that is damaged or not complete gives an error.
pub fn read(data: &[u8]) -> Result<Vec<Section>, String> {
    if !data.starts_with(MAGIC) {
        return Err("the file is not a recording of version 1".to_owned());
    }
    let mut rest = data.get(START_SIZE..).ok_or(NOT_COMPLETE)?;
    let mut sections = Vec::new();
    loop {
        let section = read_section(&mut rest)?;
        if section.name == "END" {
            return Ok(sections);
        }
        sections.push(section);
    }
}

/// Moves `rest` to the subsequent section.
fn read_section(rest: &mut &[u8]) -> Result<Section, String> {
    let start = *rest;
    let name = take(rest, NAME_SIZE)?;
    let [
        instruction,
        kind,
        base,
        step,
        count,
        input_count,
        output_count,
        s,
        t,
        d,
        condition,
    ] = words(take(rest, HEADER_WORDS * 4)?)[..]
    else {
        return Err(NOT_COMPLETE.to_owned());
    };
    let [count, input_count, output_count] = [count, input_count, output_count].map(|n| n as usize);
    let operands = if kind == STORED_OPERANDS {
        Operands::Stored(words(take(rest, count * input_count * 4)?))
    } else {
        let kind = match kind {
            0 => Kind::Spread,
            1 => Kind::Fixed,
            2 => Kind::Random,
            _ => return Err(format!("the kind {kind} is unknown")),
        };
        Operands::Calculated { kind, base, step }
    };
    let results = words(take(rest, count * output_count * 4)?);
    let size = start.len() - rest.len();
    if words(take(rest, 4)?) != [checksum(&start[..size])] {
        return Err("the checksum of a section is not correct".to_owned());
    }
    Ok(Section {
        name: String::from_utf8_lossy(name)
            .trim_end_matches('\0')
            .to_owned(),
        instruction,
        operands,
        count,
        input_count,
        output_count,
        prefixes: [s, t, d],
        condition,
        results,
    })
}

fn take<'a>(rest: &mut &'a [u8], size: usize) -> Result<&'a [u8], String> {
    let (part, after) = rest.split_at_checked(size).ok_or(NOT_COMPLETE)?;
    *rest = after;
    Ok(part)
}

fn words(bytes: &[u8]) -> Vec<u32> {
    let words = bytes.as_chunks().0.iter();
    words.map(|&word| u32::from_le_bytes(word)).collect()
}

/// The CRC-32 of zlib.
fn checksum(bytes: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|index| {
        (0..8).fold(index as u32, |value, _| {
            value >> 1 ^ if value & 1 == 1 { 0xEDB8_8320 } else { 0 }
        })
    });
    !bytes.iter().fold(u32::MAX, |sum, &byte| {
        sum >> 8 ^ table[usize::from(sum as u8 ^ byte)]
    })
}

const NAME: [u8; 16] = *b"vabs.s\0\0\0\0\0\0\0\0\0\0";
const END: [u8; 16] = *b"END\0\0\0\0\0\0\0\0\0\0\0\0\0";

/// A section with a correct checksum.
#[cfg(test)]
fn section(name: [u8; 16], words: &[u32], checksum: u32) -> Vec<u8> {
    let words = words.iter().chain([&checksum]);
    let words = words.flat_map(|word| word.to_le_bytes());
    name.into_iter().chain(words).collect()
}

#[cfg(test)]
fn file(sections: &[Vec<u8>]) -> Vec<u8> {
    let start = b"VFPUREC\0\x01\0\0\0\x10\0\x06\x06".to_vec();
    [&[start], sections].concat().concat()
}

/// Two calculations with stored operands.
const STORED: [u32; 15] = [7, 3, 0, 0, 2, 1, 1, 10, 20, 30, 40, 1, 2, 3, 4];
const NOTHING: [u32; 11] = [0; 11];
/// Python calculated the checksums.
const STORED_CRC: u32 = 0x9EA8_5706;
const END_CRC: u32 = 0x102B_C578;

#[test]
fn a_section_has_its_operands_and_results() {
    let stored = section(NAME, &STORED, STORED_CRC);
    let end = section(END, &NOTHING, END_CRC);
    let sections = read(&file(&[stored, end])).unwrap();
    let expected = Section {
        name: "vabs.s".to_owned(),
        instruction: 7,
        operands: Operands::Stored(vec![1, 2]),
        count: 2,
        input_count: 1,
        output_count: 1,
        prefixes: [10, 20, 30],
        condition: 40,
        results: vec![3, 4],
    };
    assert_eq!(sections, [expected]);
    assert_eq!(sections[0].operands(1)[..2], [2, 0]);
    assert_eq!(sections[0].results(1), [4]);
}

#[test]
fn a_damaged_file_is_an_error() {
    let stored = section(NAME, &STORED, STORED_CRC);
    let end = section(END, &NOTHING, END_CRC);
    let good = file(&[stored, end]);
    assert!(read(&good).is_ok());
    for (bytes, reason) in [
        (good[..good.len() - 1].to_vec(), "not complete"),
        (good[..20].to_vec(), "not complete"),
        (b"other".to_vec(), "not a recording"),
        ([&good[..80], &[9], &good[81..]].concat(), "checksum"),
    ] {
        let error = read(&bytes).unwrap_err();
        assert!(error.contains(reason), "{error}, {reason}");
    }
}
