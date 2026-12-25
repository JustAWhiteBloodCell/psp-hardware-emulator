//! The commands of the stick, which move sectors. Each function gives the new value of the INT
//! register. See docs/hardware/memory-stick-media.md#commands.

use super::{
    storage::{SECTOR_SIZE, Sector, Storage, StorageError},
    unsupported,
};
use crate::{
    crypto::sha1::sha1,
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

const READ_DATA: u8 = 0x20;
const WRITE_DATA: u8 = 0x21;
const STOP: u8 = 0x25;

/// The bits of the INT register.
const REFUSED: u8 = 1 << 0;
const NEEDS_PACKET: u8 = 1 << 5;
const ERROR: u8 = 1 << 6;
pub(super) const COMPLETE: u8 = 1 << 7;

/// The sectors that a command did not move yet.
#[derive(Clone, Copy)]
struct Rest {
    first: u32,
    count: u16,
}

enum Phase {
    Idle,
    /// The stick already has the data of the first sector.
    Read(Rest, Box<Sector>),
    Write(Rest),
}

pub(super) struct Commands {
    storage: Box<dyn Storage>,
    phase: Phase,
}

impl Commands {
    pub(super) fn new(storage: Box<dyn Storage>) -> Self {
        Self {
            storage,
            phase: Phase::Idle,
        }
    }

    pub(super) fn is_protected(&self) -> bool {
        self.storage.is_protected()
    }

    pub(super) fn start(&mut self, command: u8, count: u16, first: u32) -> Result<u8, Fault> {
        if command == STOP {
            self.phase = Phase::Idle;
            return Ok(COMPLETE);
        }
        if command != READ_DATA && command != WRITE_DATA {
            return Err(unsupported("the command of the stick", command.into()));
        }
        if !self.phase.is_idle() {
            return Err(unsupported("a command during the transfer", command.into()));
        }
        if count == 0 {
            return Err(unsupported("a command with the data count", 0));
        }
        let rest = Rest { first, count };
        if !self.has(rest) {
            Ok(COMPLETE | REFUSED)
        } else if command == READ_DATA {
            Ok(self.prepare(rest))
        } else if self.is_protected() {
            Ok(COMPLETE | ERROR | REFUSED)
        } else {
            self.phase = Phase::Write(rest);
            Ok(NEEDS_PACKET)
        }
    }

    fn has(&self, rest: Rest) -> bool {
        let end = rest.first.checked_add(rest.count.into());
        end.is_some_and(|end| end <= self.storage.sector_count())
    }

    /// Reads the first sector for the next packet.
    fn prepare(&mut self, rest: Rest) -> u8 {
        let mut sector = Box::new([0; SECTOR_SIZE]);
        match self.storage.read_sector(rest.first, &mut sector) {
            Ok(()) => {
                self.phase = Phase::Read(rest, sector);
                NEEDS_PACKET
            }
            Err(StorageError) => COMPLETE | ERROR,
        }
    }

    /// The data of a packet and the new INT, if a read is active.
    pub(super) fn send_sector(&mut self) -> Option<(Vec<u8>, u8)> {
        let Phase::Read(rest, sector) = &self.phase else {
            return None;
        };
        let (data, next) = (sector.to_vec(), rest.next());
        self.phase = Phase::Idle;
        let interrupt = next.map_or(COMPLETE, |next| self.prepare(next));
        Some((data, interrupt))
    }

    /// The new INT, if a write is active.
    pub(super) fn receive_sector(&mut self, sector: &Sector) -> Option<u8> {
        let Phase::Write(rest) = self.phase else {
            return None;
        };
        self.phase = Phase::Idle;
        if self.storage.write_sector(rest.first, sector) == Err(StorageError) {
            return Some(COMPLETE | ERROR);
        }
        let Some(next) = rest.next() else {
            return Some(COMPLETE);
        };
        self.phase = Phase::Write(next);
        Some(NEEDS_PACKET)
    }

    /// The number of sectors, and the hash of the first one. A write to a different sector
    /// does not change it. See docs/design.md#saved-states
    fn identity(&mut self) -> (u32, [u8; 20]) {
        let mut sector = [0; SECTOR_SIZE];
        if self.storage.read_sector(0, &mut sector).is_err() {
            // After an error, the bytes have no meaning.
            sector.fill(0);
        }
        (self.storage.sector_count(), sha1(&sector))
    }
}

impl Rest {
    fn next(self) -> Option<Self> {
        (self.count > 1).then(|| Self {
            first: self.first + 1,
            count: self.count - 1,
        })
    }
}

impl Value for Commands {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let present = self.identity();
        // The storage is a file of the user. The state only identifies it.
        let Self { storage: _, phase } = self;
        let mut saved = present;
        section.value(&mut saved.0)?;
        section.value(&mut saved.1)?;
        section.check(
            saved == present,
            "it needs the Memory Stick of the saved state",
        )?;
        section.value(phase)?;
        let is_inside = match phase {
            Phase::Idle => true,
            Phase::Read(rest, _) | Phase::Write(rest) => {
                let rest = *rest;
                rest.count > 0 && self.has(rest)
            }
        };
        section.check(is_inside, "the sectors of a command")
    }
}

impl Phase {
    fn is_idle(&self) -> bool {
        match self {
            Self::Idle => true,
            Self::Read(..) | Self::Write(_) => false,
        }
    }

    /// The numbers in the file. Do not change them.
    fn number(&self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Read(..) => 1,
            Self::Write(_) => 2,
        }
    }
}

impl Value for Phase {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let mut number = self.number();
        section.value(&mut number)?;
        section.check(number <= 2, "the command of the stick")?;
        if number != self.number() {
            let rest = Rest { first: 0, count: 0 };
            *self = match number {
                1 => Self::Read(rest, Box::new([0; SECTOR_SIZE])),
                2 => Self::Write(rest),
                _ => Self::Idle,
            };
        }
        match self {
            Self::Idle => Ok(()),
            Self::Read(rest, sector) => {
                section.value(rest)?;
                section.bytes(sector.as_mut())
            }
            Self::Write(rest) => section.value(rest),
        }
    }
}

impl Value for Rest {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { first, count } = self;
        section.value(first)?;
        section.value(count)
    }
}
