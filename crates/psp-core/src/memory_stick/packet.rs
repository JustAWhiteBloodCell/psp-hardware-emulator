//! The packets between the controller and the stick. See docs/hardware/memory-stick.md#packets.

use super::unsupported;
use crate::fault::Fault;

const SIZE_BITS: u32 = 0x3FF;
/// The FIFO moves this number of bytes at a time.
const UNIT: usize = 8;
const WORDS_IN_UNIT: usize = 2;

/// See docs/hardware/memory-stick-media.md#packets
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Code {
    ReadMagicGateStatus = 1,
    ReadLongData = 2,
    ReadShortData = 3,
    ReadRegisters = 4,
    GetInterrupt = 7,
    SelectRegisters = 8,
    SetLongCommand = 9,
    WriteRegisters = 11,
    WriteShortData = 12,
    WriteLongData = 13,
    SetCommand = 14,
}

const CODES: [Code; 11] = [
    Code::ReadMagicGateStatus,
    Code::ReadLongData,
    Code::ReadShortData,
    Code::ReadRegisters,
    Code::GetInterrupt,
    Code::SelectRegisters,
    Code::SetLongCommand,
    Code::WriteRegisters,
    Code::WriteShortData,
    Code::WriteLongData,
    Code::SetCommand,
];

impl Code {
    pub(super) fn from_number(number: u32) -> Option<Self> {
        CODES.into_iter().find(|code| code.number() == number)
    }

    pub(super) fn number(self) -> u32 {
        self as u32
    }

    pub(super) fn is_from_stick(self) -> bool {
        match self {
            Self::ReadMagicGateStatus
            | Self::ReadLongData
            | Self::ReadShortData
            | Self::ReadRegisters
            | Self::GetInterrupt => true,
            Self::SelectRegisters
            | Self::SetLongCommand
            | Self::WriteRegisters
            | Self::WriteShortData
            | Self::WriteLongData
            | Self::SetCommand => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Packet {
    pub(super) code: Code,
    /// The bytes of its data, from 1 to 1023.
    pub(super) size: usize,
}

impl Packet {
    /// The value has the format of the packet register.
    pub(super) fn parse(value: u32) -> Result<Self, Fault> {
        let number = value >> 12;
        let code = Code::from_number(number).ok_or(unsupported("the packet code", number))?;
        let size = value & SIZE_BITS;
        if size == 0 || value & 0xFFF != size {
            return Err(unsupported("the packet", value));
        }
        Ok(Self {
            code,
            size: size as usize,
        })
    }

    /// The value of the packet register.
    pub(super) fn register(self) -> u32 {
        self.code.number() << 12 | self.size as u32
    }

    /// Tells if the FIFO moves no bytes after the end of the data.
    pub(super) fn has_full_units(self) -> bool {
        self.size.is_multiple_of(UNIT)
    }

    /// The words that go through the FIFO.
    pub(super) fn fifo_words(self) -> usize {
        self.size.div_ceil(UNIT) * WORDS_IN_UNIT
    }
}
