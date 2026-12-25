//! The packets between the controller and the stick. See docs/hardware/memory-stick.md#packets.

use super::unsupported;
use crate::fault::Fault;

const SIZE_BITS: u32 = 0x3FF;
/// The FIFO moves this number of bytes at a time.
const UNIT: usize = 8;

/// See docs/hardware/memory-stick-media.md#packets
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Code {
    ReadMagicGateStatus,
    ReadLongData,
    ReadShortData,
    ReadRegisters,
    GetInterrupt,
    SelectRegisters,
    SetLongCommand,
    WriteRegisters,
    WriteShortData,
    WriteLongData,
    SetCommand,
}

impl Code {
    fn find(number: u32) -> Option<Self> {
        Some(match number {
            1 => Self::ReadMagicGateStatus,
            2 => Self::ReadLongData,
            3 => Self::ReadShortData,
            4 => Self::ReadRegisters,
            7 => Self::GetInterrupt,
            8 => Self::SelectRegisters,
            9 => Self::SetLongCommand,
            11 => Self::WriteRegisters,
            12 => Self::WriteShortData,
            13 => Self::WriteLongData,
            14 => Self::SetCommand,
            _ => return None,
        })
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
        let code = Code::find(number).ok_or(unsupported("the packet code", number))?;
        let size = value & SIZE_BITS;
        if size == 0 || value & 0xFFF != size {
            return Err(unsupported("the packet", value));
        }
        Ok(Self {
            code,
            size: size as usize,
        })
    }

    /// The bytes that go through the FIFO.
    pub(super) fn padded_size(self) -> usize {
        self.size.next_multiple_of(UNIT)
    }
}
