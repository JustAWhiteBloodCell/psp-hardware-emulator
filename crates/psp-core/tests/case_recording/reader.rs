//! Reads the file of the case recorder. See tools/case_record/README.md#file-format

use crate::{
    recorded_file::{NOT_COMPLETE, checksum, take, words},
    state::Kind,
};

pub const CODE_WORDS: usize = 8;

/// One short program, with the state before it and after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub code: [u32; CODE_WORDS],
    pub before: Vec<u32>,
    pub after: Vec<u32>,
}

/// Cases that examine one subject.
#[derive(Debug, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub kind: Kind,
    pub cases: Vec<Case>,
}

const MAGIC: &[u8] = b"PSPCASE\0\x01\0\0\0";
/// The magic number, the version and the firmware.
const START_SIZE: usize = 16;
const NAME_SIZE: usize = 16;
const END: &str = "END";

/// A file that is damaged or not complete gives an error.
pub fn read(data: &[u8]) -> Result<Vec<Group>, String> {
    if !data.starts_with(MAGIC) {
        return Err("the file is not a case recording of version 1".to_owned());
    }
    let mut rest = data.get(START_SIZE..).ok_or(NOT_COMPLETE)?;
    let mut groups = Vec::new();
    loop {
        let group = read_group(&mut rest)?;
        if group.name == END {
            return Ok(groups);
        }
        groups.push(group);
    }
}

/// Moves `rest` to the subsequent group.
fn read_group(rest: &mut &[u8]) -> Result<Group, String> {
    let start = *rest;
    let name = String::from_utf8_lossy(take(rest, NAME_SIZE)?);
    let name = name.trim_end_matches('\0').to_owned();
    let [kind, count] = words(take(rest, 8)?)[..] else {
        return Err(NOT_COMPLETE.to_owned());
    };
    let kind = Kind::from_number(kind).ok_or(format!("the kind {kind} is unknown"))?;
    let cases = (0..count).map(|_| read_case(rest, kind));
    let cases = cases.collect::<Result<_, _>>()?;
    let size = start.len() - rest.len();
    if words(take(rest, 4)?) != [checksum(&start[..size])] {
        return Err(format!("the checksum of the group {name} is not correct"));
    }
    Ok(Group { name, kind, cases })
}

fn read_case(rest: &mut &[u8], kind: Kind) -> Result<Case, String> {
    let code = words(take(rest, CODE_WORDS * 4)?);
    let mut state = || take(rest, kind.size() * 4).map(words);
    Ok(Case {
        code: code.try_into().map_err(|_| NOT_COMPLETE)?,
        before: state()?,
        after: state()?,
    })
}

/// The bytes of a file with one group.
#[cfg(test)]
fn file(name: &[u8; 16], kind: u32, cases: &[Case]) -> Vec<u8> {
    let mut data = [MAGIC, &[0x10, 0, 6, 6]].concat();
    let end = (b"END\0\0\0\0\0\0\0\0\0\0\0\0\0", 0, &[][..]);
    for (name, kind, cases) in [(name, kind, cases), end] {
        let numbers = [kind, cases.len() as u32].into_iter();
        let cases = cases.iter();
        let contents = cases.flat_map(|c| [&c.code[..], &c.before, &c.after].concat());
        let bytes = numbers.chain(contents).flat_map(u32::to_le_bytes);
        let group: Vec<u8> = name.iter().copied().chain(bytes).collect();
        data.extend(&group);
        data.extend(checksum(&group).to_le_bytes());
    }
    data
}

#[cfg(test)]
const NAME: &[u8; 16] = b"two words\0\0\0\0\0\0\0";

#[cfg(test)]
fn invented(kind: Kind) -> Case {
    let size = kind.size() as u32;
    Case {
        code: [1, 2, 3, 4, 5, 6, 7, 8],
        before: (100..100 + size).collect(),
        after: (500..500 + size).collect(),
    }
}

#[test]
fn a_group_has_its_cases() {
    for (number, kind) in [(0, Kind::Scalar), (1, Kind::Vector)] {
        let cases = vec![invented(kind); 2];
        let name = "two words".to_owned();
        let groups = read(&file(NAME, number, &cases));
        assert_eq!(groups, Ok(vec![Group { name, kind, cases }]));
    }
}

#[test]
fn a_damaged_file_is_an_error() {
    let good = file(NAME, 0, &[invented(Kind::Scalar)]);
    for (bytes, reason) in [
        (good[..good.len() - 1].to_vec(), "not complete"),
        (good[..60].to_vec(), "not complete"),
        (b"VFPUREC\0\x01\0\0\0".to_vec(), "not a case recording"),
        ([&good[..70], &[9], &good[71..]].concat(), "two words"),
        (file(NAME, 2, &[]), "kind 2"),
    ] {
        let error = read(&bytes).unwrap_err();
        assert!(error.contains(reason), "{error}, {reason}");
    }
}
