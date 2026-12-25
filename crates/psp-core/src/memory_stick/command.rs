//! The commands of the stick, which move sectors. Each function gives the new value of the INT
//! register. See docs/hardware/memory-stick-media.md#commands.

use super::{
    attributes::{self, Geometry},
    format::{self, FormatError},
    storage::{SECTOR_SIZE, Sector, Storage, StorageError},
    unsupported,
};
use crate::{
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

const FORMAT: u8 = 0x10;
const SLEEP: u8 = 0x11;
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
    count: u32,
}

enum Phase {
    Idle,
    /// The stick already has the data of the first sector.
    Read(Rest, Box<Sector>),
    Write(Rest),
    /// The next command ends it.
    Sleep,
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

    pub(super) fn is_asleep(&self) -> bool {
        match self.phase {
            Phase::Sleep => true,
            Phase::Idle | Phase::Read(..) | Phase::Write(_) => false,
        }
    }

    pub(super) fn start(&mut self, command: u8, count: u16, first: u32) -> Result<u8, Fault> {
        if command == STOP {
            self.phase = Phase::Idle;
            return Ok(COMPLETE);
        }
        if self.phase.is_transfer() {
            return Err(unsupported("a command during the transfer", command.into()));
        }
        self.phase = Phase::Idle;
        let area = match command {
            FORMAT => return self.format(count),
            SLEEP => {
                self.phase = Phase::Sleep;
                return Ok(COMPLETE);
            }
            READ_DATA | WRITE_DATA => Area::User,
            READ_ATTRIBUTES => Area::Attributes,
            _ => return Err(unsupported("the command of the stick", command.into())),
        };
        let count = match (count, command) {
            (0, WRITE_DATA) => self.count_to_end(first),
            (0, _) => return Err(unsupported("a command with the data count", 0)),
            _ => count.into(),
        };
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

    /// A write with the count 0 continues until STOP. The driver of 2.50 uses it. If the first
    /// sector is after the end, the count is 1, so that the stick refuses it.
    fn count_to_end(&self, first: u32) -> u32 {
        self.storage.sector_count().saturating_sub(first).max(1)
    }

    /// The driver of 1.50 always gives 0 as the count.
    fn format(&mut self, count: u16) -> Result<u8, Fault> {
        if count != 0 {
            return Err(unsupported("a format with the data count", count.into()));
        }
        if self.is_protected() {
            return Ok(COMPLETE | ERROR | REFUSED);
        }
        match format::format(self.storage.as_mut()) {
            Ok(()) => Ok(COMPLETE),
            Err(FormatError::Storage) => Ok(COMPLETE | ERROR),
            Err(FormatError::NoVolume) => Err(unsupported(
                "a format of a stick with no FAT volume in the partition",
                0,
            )),
        }
    }

    fn has(&self, rest: Rest) -> bool {
        let end = rest.first.checked_add(rest.count);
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

    /// The number of sectors, and the identity that the storage gives. If the host cannot
    /// read the storage, the identity is 0. See docs/design.md#saved-states
    fn identity(&mut self) -> (u32, [u8; 20]) {
        let identity = self.storage.identity().unwrap_or_default();
        (self.storage.sector_count(), identity)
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
            Phase::Idle | Phase::Sleep => true,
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
    fn is_transfer(&self) -> bool {
        match self {
            Self::Idle | Self::Sleep => false,
            Self::Read(..) | Self::Write(_) => true,
        }
    }

    /// The numbers in the file. Do not change them.
    fn number(&self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Read(..) => 1,
            Self::Write(_) => 2,
            Self::Sleep => 3,
        }
    }
}

impl Value for Phase {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let mut number = self.number();
        section.value(&mut number)?;
        section.check(number <= 3, "the command of the stick")?;
        if number != self.number() {
            let rest = Rest {
                area: Area::User,
                first: 0,
                count: 0,
            };
            *self = match number {
                1 => Self::Read(rest, Box::new([0; SECTOR_SIZE])),
                2 => Self::Write(rest),
                3 => Self::Sleep,
                _ => Self::Idle,
            };
        }
        match self {
            Self::Idle | Self::Sleep => Ok(()),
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
