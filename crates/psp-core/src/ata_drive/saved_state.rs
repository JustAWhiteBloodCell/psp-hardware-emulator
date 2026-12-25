//! See docs/design.md#saved-states

use super::{AtaDrive, Phase};
use crate::{
    ata_packet::{DRIVE_DATA_SIZE, PACKET_SIZE},
    crypto::sha1::sha1,
    disc::{Disc, SECTOR_SIZE},
    saved_state::{Section, StateError, Value},
};

/// See docs/hardware/umd.md#packets
const LONGEST_ANSWER: usize = DRIVE_DATA_SIZE;
/// The driver can send this number of bytes after a packet.
const LONGEST_SETTINGS: usize = DRIVE_DATA_SIZE;
/// A packet can ask for this number of sectors.
const MOST_SECTORS: usize = u16::MAX as usize;
/// The primary volume descriptor of an ISO 9660 file system.
const DESCRIPTOR_SECTOR: u32 = 16;

impl Value for AtaDrive {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            phase,
            sense,
            uses_dma,
            // The disc is a file of the user. The state only identifies it.
            disc,
            // This is an option of the new run.
            refuses_discs: _,
            disc_has_power,
            is_asleep,
            warnings,
        } = self;
        let present = disc.as_mut().map(|disc| identity(disc.as_mut()));
        let mut saved = present;
        section.value(&mut saved)?;
        section.check(saved == present, "it needs the disc of the saved state")?;
        section.value(phase)?;
        section.value(sense)?;
        section.value(uses_dma)?;
        section.value(disc_has_power)?;
        section.value(is_asleep)?;
        section.value(warnings)
    }
}

/// The number of sectors, and the hash of one sector. A hash of a complete disc is slow.
fn identity(disc: &mut dyn Disc) -> Identity {
    let mut sector = [0; SECTOR_SIZE];
    if disc.read_sector(DESCRIPTOR_SECTOR, &mut sector).is_err() {
        // After an error, the bytes have no meaning.
        sector.fill(0);
    }
    Identity {
        sector_count: disc.sector_count(),
        descriptor: sha1(&sector),
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Identity {
    sector_count: u32,
    descriptor: [u8; 20],
}

impl Value for Identity {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            sector_count,
            descriptor,
        } = self;
        section.value(sector_count)?;
        section.value(descriptor)
    }
}

impl Phase {
    /// The numbers in the file. Do not change them.
    fn number(&self) -> u8 {
        match self {
            Self::AfterReset => 0,
            Self::Packet { .. } => 1,
            Self::Answer { .. } => 2,
            Self::DiscCheck => 3,
            Self::Sectors(_) => 4,
            Self::Settings { .. } => 5,
            Self::Complete => 6,
        }
    }

    /// The section then gives the contents.
    fn without_contents(number: u8) -> Option<Self> {
        Some(match number {
            0 => Self::AfterReset,
            1 => Self::Packet {
                bytes: [0; PACKET_SIZE],
                received: 0,
            },
            2 => Self::Answer {
                bytes: Vec::new(),
                sent: 0,
            },
            3 => Self::DiscCheck,
            4 => Self::Sectors(Vec::new()),
            5 => Self::Settings {
                missing: LONGEST_SETTINGS,
            },
            6 => Self::Complete,
            _ => return None,
        })
    }
}

impl Value for Phase {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let mut number = self.number();
        section.value(&mut number)?;
        if number != self.number() {
            let phase = Self::without_contents(number);
            section.check(phase.is_some(), "the phase of a packet")?;
            *self = phase.unwrap_or(Self::AfterReset);
        }
        match self {
            Self::AfterReset | Self::DiscCheck | Self::Complete => Ok(()),
            Self::Packet { bytes, received } => {
                section.value(bytes)?;
                position(received, PACKET_SIZE, section)
            }
            Self::Answer { bytes, sent } => {
                section.list(bytes, LONGEST_ANSWER)?;
                position(sent, bytes.len(), section)
            }
            Self::Sectors(bytes) => section.list(bytes, MOST_SECTORS * SECTOR_SIZE),
            Self::Settings { missing } => {
                // The last bytes end the phase, so the number is never 0.
                let mut after_next = *missing - 2;
                position(&mut after_next, LONGEST_SETTINGS, section)?;
                *missing = after_next + 2;
                Ok(())
            }
        }
    }
}

/// The CPU moves two bytes at a time, and the phase changes at the end.
fn position(at: &mut usize, end: usize, section: &mut Section<'_>) -> Result<(), StateError> {
    let mut number = *at as u32;
    section.value(&mut number)?;
    *at = number as usize;
    let is_correct = *at < end && at.is_multiple_of(2);
    section.check(is_correct, "the position in the data of a packet")
}
