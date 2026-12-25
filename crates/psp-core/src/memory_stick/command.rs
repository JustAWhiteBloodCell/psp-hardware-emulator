//! The commands of the stick, which move sectors. Each function gives the new value of the INT
//! register. See docs/hardware/memory-stick-media.md#commands.

use super::{
    attributes::{self, Geometry},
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
const READ_ATTRIBUTES: u8 = 0x24;
const STOP: u8 = 0x25;

/// The bits of the INT register.
const REFUSED: u8 = 1 << 0;
const NEEDS_PACKET: u8 = 1 << 5;
const ERROR: u8 = 1 << 6;
pub(super) const COMPLETE: u8 = 1 << 7;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Area {
    User,
    Attributes,
}

/// The sectors that a command did not move yet.
#[derive(Clone, Copy)]
struct Rest {
    area: Area,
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

    pub(super) fn reset(&mut self) {
        self.phase = Phase::Idle;
    }

    pub(super) fn is_protected(&self) -> bool {
        self.storage.is_protected()
    }

    pub(super) fn start(&mut self, command: u8, count: u16, first: u32) -> Result<u8, Fault> {
        if command == STOP {
            self.phase = Phase::Idle;
            return Ok(COMPLETE);
        }
        let area = match command {
            READ_DATA | WRITE_DATA => Area::User,
            READ_ATTRIBUTES => Area::Attributes,
            _ => return Err(unsupported("the command of the stick", command.into())),
        };
        if !self.phase.is_idle() {
            return Err(unsupported("a command during the transfer", command.into()));
        }
        if count == 0 {
            return Err(unsupported("a command with the data count", 0));
        }
        let rest = Rest { area, first, count };
        if !self.has(rest) {
            Ok(COMPLETE | REFUSED)
        } else if command != WRITE_DATA {
            self.prepare(rest)
        } else if self.is_protected() {
            Ok(COMPLETE | ERROR | REFUSED)
        } else {
            self.phase = Phase::Write(rest);
            Ok(NEEDS_PACKET)
        }
    }

    fn has(&self, rest: Rest) -> bool {
        let end = rest.first.checked_add(rest.count.into());
        let limit = match rest.area {
            Area::User => self.storage.sector_count(),
            Area::Attributes => attributes::SECTORS,
        };
        end.is_some_and(|end| end <= limit)
    }

    /// Reads the first sector for the next packet.
    fn prepare(&mut self, rest: Rest) -> Result<u8, Fault> {
        let storage = self.storage.as_mut();
        let sector = match rest.area {
            Area::User => {
                let mut sector = [0; SECTOR_SIZE];
                let result = storage.read_sector(rest.first, &mut sector);
                result.map(|()| sector)
            }
            Area::Attributes => {
                let count = storage.sector_count();
                let unknown = unsupported("a stick with the number of sectors", count);
                let geometry = Geometry::new(count).ok_or(unknown)?;
                attributes::read(storage, geometry, rest.first)
            }
        };
        let Ok(sector) = sector else {
            return Ok(COMPLETE | ERROR);
        };
        self.phase = Phase::Read(rest, Box::new(sector));
        Ok(NEEDS_PACKET)
    }

    /// The data of a packet and the new INT, if a read is active.
    pub(super) fn send_sector(&mut self) -> Result<Option<(Vec<u8>, u8)>, Fault> {
        let Phase::Read(rest, sector) = &self.phase else {
            return Ok(None);
        };
        let (data, next) = (sector.to_vec(), rest.next());
        self.phase = Phase::Idle;
        let interrupt = next.map_or(Ok(COMPLETE), |next| self.prepare(next))?;
        Ok(Some((data, interrupt)))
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
            area: self.area,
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
            Phase::Read(rest, _) => {
                let rest = *rest;
                rest.count > 0 && self.has(rest)
            }
            Phase::Write(rest) => {
                let rest = *rest;
                rest.area == Area::User && rest.count > 0 && self.has(rest)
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
            let rest = Rest {
                area: Area::User,
                first: 0,
                count: 0,
            };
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
        let Self { area, first, count } = self;
        let mut has_attributes = *area == Area::Attributes;
        section.value(&mut has_attributes)?;
        *area = if has_attributes {
            Area::Attributes
        } else {
            Area::User
        };
        section.value(first)?;
        section.value(count)
    }
}
