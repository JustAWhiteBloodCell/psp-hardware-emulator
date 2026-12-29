//! Checks that each device with a state must pass.

use psp_core::{
    crypto::sha1::sha1,
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
    saved_state::{StateError, StateFile},
};

/// Cycles from less than one step of the slowest clock to some pictures of the LCD.
const WAITS: [u32; 6] = [0, 1, 1000, 50_000, 1_000_000, 10_000_000];
/// The magic value and the version of the file.
const HEADER: usize = 12;
const HASH: usize = 20;

pub fn save(device: &mut impl Device) -> Vec<u8> {
    let mut file = StateFile::save();
    device.state(&mut file).unwrap();
    file.into_bytes().unwrap()
}

pub fn load<T: Device>(mut device: T, bytes: &[u8]) -> Result<T, StateError> {
    let mut file = StateFile::load(bytes)?;
    device.state(&mut file)?;
    file.end()?;
    Ok(device)
}

/// The file of a program that did not have the last section of a device yet.
pub fn without_last_section(bytes: &[u8]) -> Vec<u8> {
    let number = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let mut last = HEADER;
    let mut next = HEADER;
    while next < bytes.len() - HASH {
        last = next;
        let name_end = last + 4 + number(last);
        next = name_end + 8 + number(name_end + 4);
    }
    let mut old = bytes[..last].to_vec();
    old.extend(sha1(&old));
    old
}

pub fn write(device: &mut impl Device, writes: &[(u32, u32)]) {
    let mut memory = Memory::local_ram();
    for &(offset, value) in writes {
        device.write(offset, value, &mut memory).unwrap();
    }
}

/// An interrupt line, the next event and the registers with each width.
type Observation = (u64, Option<u64>, Vec<[Option<Result<u32, Fault>>; 3]>);

/// All that a program can see, at some moments.
fn observe(device: &mut impl Device, size: u32) -> Vec<Observation> {
    let observe_now = |cycles| {
        device.advance(cycles);
        let registers = (0..size).map(|offset| {
            let word = offset.is_multiple_of(4).then(|| device.read(offset));
            let half = offset.is_multiple_of(2);
            let half = half.then(|| device.read_narrow(offset, Narrow::Bits16));
            let byte = device.read_narrow(offset, Narrow::Bits8);
            [word, half.flatten(), byte]
        });
        let registers = registers.collect();
        (device.interrupts(), device.cycles_to_event(), registers)
    };
    WAITS.into_iter().map(observe_now).collect()
}

/// A device that continues from its state does the same as the one that did not stop. Give a
/// device in which each field has an unusual value.
pub fn check<T: Device>(size: u32, new: impl Fn() -> T, mut device: T) {
    let bytes = save(&mut device);
    let mut loaded = load(new(), &bytes).unwrap();
    assert_eq!(save(&mut loaded), bytes, "the second save");
    assert_eq!(loaded.warnings(), device.warnings());
    check_damage(size, new, &bytes);
    let expected = observe(&mut device, size);
    assert_eq!(observe(&mut loaded, size), expected);
}

/// The device refuses a damaged state, or it operates with it. There is never a panic.
fn check_damage<T: Device>(size: u32, new: impl Fn() -> T, good: &[u8]) {
    let data = &good[..good.len() - HASH];
    for at in HEADER..data.len() {
        for change in [0x01, 0x80, 0xFF] {
            let mut bytes = data.to_vec();
            bytes[at] ^= change;
            bytes.extend(sha1(&bytes));
            if let Ok(mut device) = load(new(), &bytes) {
                observe(&mut device, size);
            }
        }
    }
}
