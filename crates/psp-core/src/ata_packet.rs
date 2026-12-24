//! The packets of the ATAPI drive and its answers. See docs/hardware/umd.md#packets

pub const PACKET_SIZE: usize = 12;
pub type Packet = [u8; PACKET_SIZE];

pub const TEST_UNIT_READY: Packet = [0; PACKET_SIZE];
pub const REQUEST_SENSE: Packet = with_length(0x03, SENSE_SIZE);
pub const INQUIRY: Packet = with_length(0x12, INQUIRY_SIZE);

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
}

impl Sense {
    pub const NO_ERROR: Self = Self { key: 0, code: 0 };
    pub const NO_DISC: Self = Self { key: 2, code: 0x3A };

    pub fn answer(self) -> Vec<u8> {
        let mut bytes = vec![0; SENSE_SIZE];
        bytes[0] = 0x70;
        bytes[2] = self.key;
        bytes[7] = 10;
        bytes[12] = self.code;
        bytes
    }
}

pub fn identity() -> Vec<u8> {
    let mut bytes = vec![0; INQUIRY_SIZE];
    bytes[0] = OPTICAL_DRIVE;
    bytes
}
