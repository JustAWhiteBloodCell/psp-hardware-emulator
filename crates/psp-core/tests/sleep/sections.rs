//! The sections of a saved state. See docs/formats/saved-state.md#layout

use std::collections::BTreeMap;

const HEADER: usize = 12;
const HASH: usize = 20;

pub fn sections(state: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut rest = &state[HEADER..state.len() - HASH];
    let mut sections = BTreeMap::new();
    while !rest.is_empty() {
        let name = take(&mut rest);
        let _version = number(&mut rest);
        let data = take(&mut rest);
        sections.insert(String::from_utf8(name).unwrap(), data);
    }
    sections
}

fn number(rest: &mut &[u8]) -> usize {
    let (bytes, others) = rest.split_first_chunk().unwrap();
    *rest = others;
    u32::from_le_bytes(*bytes) as usize
}

fn take(rest: &mut &[u8]) -> Vec<u8> {
    let size = number(rest);
    let (bytes, others) = rest.split_at(size);
    *rest = others;
    bytes.to_vec()
}
