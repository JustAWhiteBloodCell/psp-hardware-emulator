//! A small ISO file for the tests.

const SECTOR: usize = 2048;

/// The layout is in docs/formats/invented-disc.md#paramsfo
pub fn param_sfo(values: &[(&str, &str)]) -> Vec<u8> {
    let (mut entries, mut names, mut data) = (Vec::new(), Vec::new(), Vec::new());
    for (name, value) in values {
        entries.extend((names.len() as u16).to_le_bytes());
        entries.extend(0x204_u16.to_le_bytes());
        for number in [value.len() + 1, value.len() + 1, data.len()] {
            entries.extend((number as u32).to_le_bytes());
        }
        names.extend(name.bytes().chain([0]));
        data.extend(value.bytes().chain([0]));
    }
    let names_at = 20 + entries.len();
    let mut file = b"\0PSF".to_vec();
    for number in [0x101, names_at, names_at + names.len(), values.len()] {
        file.extend((number as u32).to_le_bytes());
    }
    [file, entries, names, data].concat()
}

/// A folder entry of ISO 9660.
fn entry(name: &[u8], sector: usize, size: usize) -> Vec<u8> {
    let length = (33 + name.len()).next_multiple_of(2);
    let mut bytes = vec![0; length];
    bytes[0] = length as u8;
    bytes[2..6].copy_from_slice(&(sector as u32).to_le_bytes());
    bytes[10..14].copy_from_slice(&(size as u32).to_le_bytes());
    bytes[25] = u8::from(size == SECTOR) << 1;
    bytes[32] = name.len() as u8;
    bytes[33..33 + name.len()].copy_from_slice(name);
    bytes
}

/// `PSP_GAME/PARAM.SFO` is the only file.
pub fn iso(sfo: &[u8]) -> Vec<u8> {
    const ROOT: usize = 18;
    let mut disc = vec![0; SECTOR * 21];
    let mut put = |sector: usize, offset: usize, bytes: &[u8]| {
        let at = sector * SECTOR + offset;
        disc[at..at + bytes.len()].copy_from_slice(bytes);
    };
    put(16, 0, b"\x01CD001\x01");
    put(16, 156, &entry(b"\0", ROOT, SECTOR));
    let own = [entry(b"\0", ROOT, SECTOR), entry(b"\x01", ROOT, SECTOR)].concat();
    put(ROOT, 0, &own);
    put(ROOT, own.len(), &entry(b"PSP_GAME", ROOT + 1, SECTOR));
    put(ROOT + 1, 0, &own);
    put(
        ROOT + 1,
        own.len(),
        &entry(b"PARAM.SFO", ROOT + 2, sfo.len()),
    );
    put(ROOT + 2, 0, sfo);
    disc
}
