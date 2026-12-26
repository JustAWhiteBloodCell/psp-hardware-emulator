//! The partition of a Memory Stick, with the data of `stick.changes`. The image never changes.
//! See docs/formats/stick-image.md

use console_files::{stick_changes::StickChanges, stick_image::StickImage};
use psp_core::memory_stick::{SECTOR_SIZE, Sector, Storage, StorageError};
use std::{
    fmt,
    io::{self, ErrorKind, Read, Seek, SeekFrom, Write},
    ops::ControlFlow,
    path::{Path, PathBuf},
};

/// The location of the first partition in the first sector.
const FIRST_ENTRY: usize = 446;
/// The end of the name of the copy from before the first write.
const FIRST_CHANGES: &str = ".first";
const SECTOR: u64 = SECTOR_SIZE as u64;

#[derive(Debug)]
pub enum Error {
    NoPartition,
    /// The text tells which file has the error.
    Files(String),
}

/// The caller must have the lock of the console.
pub struct StickFiles {
    image: PathBuf,
    changes: PathBuf,
}

pub struct Partition {
    image: StickImage,
    changes: StickChanges,
    first: u32,
    count: u32,
    /// The position in bytes from the start of the partition.
    at: u64,
}

impl StickFiles {
    pub fn new(image: &Path, changes: &Path) -> Self {
        Self {
            image: image.to_owned(),
            changes: changes.to_owned(),
        }
    }

    /// Keeps a copy of the changes from before the first write of the app.
    /// The person can thus go back if a write damages the stick.
    pub fn keep_first_changes(&self) -> Result<(), Error> {
        let mut name = self.changes.clone().into_os_string();
        name.push(FIRST_CHANGES);
        let copy = PathBuf::from(name);
        if copy.exists() || !self.changes.exists() {
            return Ok(());
        }
        let result = crate::copies::copy_file(&self.changes, &copy, |_| ControlFlow::Continue(()));
        result.map_err(|error| Error::Files(format!("{}: {error:?}", copy.display())))
    }

    pub fn open(&self) -> Result<Partition, Error> {
        let mut image = StickImage::open(text(&self.image)?).map_err(file_error)?;
        let changes =
            StickChanges::open(text(&self.changes)?, image.clone()).map_err(file_error)?;
        let mut sector = [0; SECTOR_SIZE];
        let read = image.read_sector(0, &mut sector);
        read.map_err(|StorageError| Error::NoPartition)?;
        let (first, count) = find(&sector, image.sector_count()).ok_or(Error::NoPartition)?;
        Ok(Partition {
            image,
            changes,
            first,
            count,
            at: 0,
        })
    }
}

impl Partition {
    /// Without this, all writes go away with this value.
    pub fn save(&self) -> Result<(), Error> {
        self.changes.save().map_err(file_error)
    }

    fn size(&self) -> u64 {
        u64::from(self.count) * SECTOR
    }

    /// The sector and the bytes in it that a transfer of this size can use now.
    fn part(&self, size: usize) -> Option<(u32, std::ops::Range<usize>)> {
        let number = u32::try_from(self.at / SECTOR).ok()?;
        let start = (self.at % SECTOR) as usize;
        let end = SECTOR_SIZE.min(start + size);
        (number < self.count).then_some((self.first + number, start..end))
    }

    fn read_sector(&mut self, number: u32) -> io::Result<Sector> {
        let mut sector = [0; SECTOR_SIZE];
        self.image
            .read_sector(number, &mut sector)
            .map_err(io_error)?;
        Ok(sector)
    }
}

impl Read for Partition {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let Some((number, range)) = self.part(bytes.len()) else {
            return Ok(0);
        };
        let size = range.len();
        bytes[..size].copy_from_slice(&self.read_sector(number)?[range]);
        self.at += size as u64;
        Ok(size)
    }
}

impl Write for Partition {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let Some((number, range)) = self.part(bytes.len()) else {
            return Ok(0);
        };
        let size = range.len();
        let mut sector = self.read_sector(number)?;
        sector[range].copy_from_slice(&bytes[..size]);
        self.image.write_sector(number, &sector).map_err(io_error)?;
        self.at += size as u64;
        Ok(size)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for Partition {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let (start, offset) = match to {
            SeekFrom::Start(at) => (at, 0),
            SeekFrom::Current(offset) => (self.at, offset),
            SeekFrom::End(offset) => (self.size(), offset),
        };
        self.at = start
            .checked_add_signed(offset)
            .ok_or(ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

/// Gives the first sector and the number of sectors.
fn find(sector: &Sector, sectors: u32) -> Option<(u32, u32)> {
    let number = |at: usize| sector[at..].first_chunk().copied().map(u32::from_le_bytes);
    let (first, count) = (number(FIRST_ENTRY + 8)?, number(FIRST_ENTRY + 12)?);
    let is_correct = sector.ends_with(b"\x55\xaa")
        && first > 0
        && count > 0
        && first.checked_add(count)? <= sectors;
    is_correct.then_some((first, count))
}

fn text(path: &Path) -> Result<&str, Error> {
    let error = || Error::Files(format!("{} is not UTF-8 text", path.display()));
    path.to_str().ok_or_else(error)
}

#[expect(clippy::needless_pass_by_value, reason = "map_err gives the value")]
fn file_error(error: Box<dyn std::error::Error>) -> Error {
    Error::Files(error.to_string())
}

fn io_error(StorageError: StorageError) -> io::Error {
    io::Error::other("the program cannot read the Memory Stick image")
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPartition => write!(f, "This file is not the image of a Memory Stick."),
            Self::Files(text) => write!(f, "The Memory Stick cannot open: {text}"),
        }
    }
}

impl std::error::Error for Error {}
