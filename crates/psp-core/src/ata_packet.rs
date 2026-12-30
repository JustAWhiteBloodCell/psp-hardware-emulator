//! The packets of the ATAPI drive and its answers. See docs/hardware/umd.md#packets

use crate::{
    disc::SectorError,
    saved_state::{Section, StateError, Value},
};

pub const PACKET_SIZE: usize = 12;
pub type Packet = [u8; PACKET_SIZE];

pub const TEST_UNIT_READY: Packet = [0; PACKET_SIZE];
pub const REQUEST_SENSE: Packet = with_length(0x03, SENSE_SIZE);
pub const INQUIRY: Packet = with_length(0x12, INQUIRY_SIZE);
pub const READ_STRUCTURE: Packet = read_structure(32);
/// The driver of 2.50 sends this one.
pub const READ_LONG_STRUCTURE: Packet = read_structure(36);
/// The names of the packets 0xF0, 0xF1 and 0xF7 are ours.
pub const DISC_TYPE: Packet = [0xF0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
/// The number of sectors is 1. See docs/hardware/umd.md#disc
pub const TYPE_OF_FIRST_SECTOR: Packet = [0xF0, 0, 0, 1, 0, 3, 0, 0, 0, 0, 0, 0];
pub const DISC_CHECK: Packet = [0xF1, 1, 0x10, 0, 0, 0, 0, 8, 0, 0, 0, 0];
/// The driver of 2.50 sends this one.
pub const NEWER_DISC_CHECK: Packet = [0xF1, 0, 0x10, 0, 0, 0, 0, 8, 0, 0, 0, 0];
pub const AFTER_CHECK: Packet = [0xF7, 0, 0x40, 0, 0, 0, 0, 0, 0, 0, 0, 0];
pub const MODE_SENSE: Packet = mode_sense(POWER_PAGE, MODE_SIZE);
/// The driver of 6.61 sends this one before `MODE_SENSE`, to get the length.
pub const SHORT_MODE_SENSE: Packet = mode_sense(POWER_PAGE, 8);
/// The page of the cache.
pub const CACHE_SENSE: Packet = mode_sense(CACHE_PAGE, CACHE_MODE_SIZE);
pub const MODE_SELECT: Packet = mode_select(0x11, MODE_SIZE);
/// The driver of 2.50 sends this one.
pub const NEWER_MODE_SELECT: Packet = mode_select(0x10, MODE_SIZE);
pub const CACHE_SELECT: Packet = mode_select(0x10, CACHE_MODE_SIZE);
/// The length is 8, and the class of the events is the power.
pub const GET_POWER: Packet = [0x4A, 1, 0, 0, 4, 0, 0, 0, POWER_SIZE as u8, 0, 0, 0];
/// The packet START STOP UNIT, which the driver uses only for this.
pub const SLEEP: Packet = [0x1B, 1, 0, 0, 0x50, 0, 0, 0, 0, 0, 0, 0];

/// The driver of 2.50 asks for 256 bytes and keeps them. The names are ours.
pub const DRIVE_DATA: Packet = [0xFC, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];
/// After a sleep, the driver sends the same bytes back.
pub const RETURN_DRIVE_DATA: Packet = [0xFD, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];

pub const READ: u8 = 0x28;

const POWER_PAGE: u8 = 0x1A;
const CACHE_PAGE: u8 = 8;
pub const MODE_SIZE: usize = 28;
pub const CACHE_MODE_SIZE: usize = 22;
const STRUCTURE_HEADER_SIZE: usize = 4;
pub const DRIVE_DATA_SIZE: usize = 256;
const POWER_SIZE: usize = 8;
const SENSE_SIZE: usize = 18;
const INQUIRY_SIZE: usize = 56;
const OPTICAL_DRIVE: u8 = 5;

const fn with_length(command: u8, length: usize) -> Packet {
    [command, 0, 0, 0, length as u8, 0, 0, 0, 0, 0, 0, 0]
}

/// The reason for the last error. See docs/hardware/umd.md#errors
#[derive(Clone, Copy, PartialEq)]
pub struct Sense {
    pub key: u8,
    code: u8,
    qualifier: u8,
}

impl Sense {
    pub const NO_ERROR: Self = Self {
        key: 0,
        code: 0,
        qualifier: 0,
    };
    pub const NO_DISC: Self = Self {
        key: 2,
        code: 0x3A,
        qualifier: 2,
    };

    pub const NOT_GENUINE: Self = Self {
        key: 9,
        code: 5,
        qualifier: 0,
    };

    pub fn of_sector(error: SectorError) -> Self {
        match error {
            SectorError::Missing => Self {
                key: 5,
                code: 0x21,
                qualifier: 0,
            },
            SectorError::Unreadable => Self {
                key: 3,
                code: 0x11,
                qualifier: 0,
            },
        }
    }

    pub fn answer(self) -> Vec<u8> {
        let mut bytes = vec![0; SENSE_SIZE];
        bytes[0] = 0x70;
        bytes[2] = self.key;
        bytes[7] = 10;
        bytes[12] = self.code;
        bytes[13] = self.qualifier;
        bytes
    }
}

/// The bits of byte 1 that a driver can set in a READ packet. See docs/hardware/umd.md#disc
pub const READ_OPTIONS: u8 = 0xF8;

/// The first sector and the number of sectors of a READ packet.
///
/// The driver can also set byte 9 and the bits of `READ_OPTIONS`, and we do not know their work.
pub fn read_range(packet: &Packet) -> Option<(u32, u16)> {
    match *packet {
        [READ, options, a, b, c, d, 0, high, low, _, 0, 0] if options & !READ_OPTIONS == 0 => {
            let count = u16::from_be_bytes([high, low]);
            (count != 0).then_some((u32::from_be_bytes([a, b, c, d]), count))
        }
        _ => None,
    }
}

pub fn identity() -> Vec<u8> {
    let mut bytes = vec![0; INQUIRY_SIZE];
    bytes[0] = OPTICAL_DRIVE;
    bytes
}

const fn read_structure(length: u8) -> Packet {
    [0xAD, 0, 0, 0, 0, 0, 0, 0, 0, length, 0, 0]
}

/// Nothing if the last sector does not go into the answer. See docs/hardware/umd.md#disc
pub fn structure(packet: &Packet, sector_count: u32) -> Option<Vec<u8>> {
    const IS_READY: u8 = 1 << 7;
    const FIRST_SECTOR: u32 = 0x3_0000;
    let last = FIRST_SECTOR.checked_add(sector_count)?.checked_sub(1)?;
    let [0, last @ ..] = last.to_be_bytes() else {
        return None;
    };
    // The length in the packet does not include the header.
    let mut bytes = vec![0; STRUCTURE_HEADER_SIZE + usize::from(packet[9])];
    bytes[4] = IS_READY;
    bytes[13..16].copy_from_slice(&last);
    Some(bytes)
}

pub fn disc_type() -> Vec<u8> {
    vec![0x08]
}

pub fn drive_data() -> Vec<u8> {
    vec![0; DRIVE_DATA_SIZE]
}

pub fn type_of_sector() -> Vec<u8> {
    vec![0x08, 0]
}

/// The event and the state of the power. See docs/hardware/umd.md#sleep-of-the-drive
pub fn power(is_asleep: bool) -> Vec<u8> {
    const POWER_CLASS: u8 = 2;
    let (event, state) = if is_asleep { (1, 5) } else { (0, 1) };
    let after_length = POWER_SIZE as u8 - 2;
    let classes = 1 << POWER_CLASS;
    vec![0, after_length, POWER_CLASS, classes, event, state, 0, 0]
}

const fn mode_sense(page: u8, size: usize) -> Packet {
    [0x5A, 8, page, 0, 0, 0, 0, 0, size as u8, 0, 0, 0]
}

const fn mode_select(flags: u8, size: usize) -> Packet {
    [0x55, flags, 0, 0, 0, 0, 0, 0, size as u8, 0, 0, 0]
}

/// The first two bytes give the number of the bytes after them, also if the answer is shorter.
pub fn mode(packet: &Packet, size: usize) -> Vec<u8> {
    let mut bytes = vec![0; size];
    bytes[1] = size as u8 - 2;
    bytes.truncate(packet[8].into());
    bytes
}

impl Value for Sense {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            key,
            code,
            qualifier,
        } = self;
        section.value(key)?;
        section.value(code)?;
        section.value(qualifier)
    }
}
