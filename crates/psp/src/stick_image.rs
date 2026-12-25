//! The image of a Memory Stick. See docs/formats/stick-image.md

use crate::{read_map::ReadMap, sector_file::SectorFile};
use psp_core::{
    crypto::sha1::sha1,
    memory_stick::{SECTOR_SIZE, Sector, Storage, StorageError},
};
use std::{cell::RefCell, collections::BTreeMap, error::Error, rc::Rc};

/// The new contents of each changed sector.
pub type Changes = BTreeMap<u32, Sector>;

/// The file never changes. All clones have the same changes, so the program can keep one
/// while the machine has the other.
#[derive(Clone)]
pub struct StickImage(Rc<RefCell<Image>>);

struct Image {
    sectors: SectorFile<SECTOR_SIZE>,
    changes: Changes,
    write_count: u64,
    reads: ReadMap,
}

impl StickImage {
    pub fn open(path: &str) -> Result<Self, Box<dyn Error>> {
        let sectors = SectorFile::open(path, "a Memory Stick image")?;
        Ok(Self(Rc::new(RefCell::new(Image {
            reads: ReadMap::new(sectors.count()),
            sectors,
            changes: Changes::new(),
            write_count: 0,
        }))))
    }

    pub fn changes(&self) -> Changes {
        self.0.borrow().changes.clone()
    }

    /// The sectors that the guest read from all clones.
    pub fn reads(&self) -> ReadMap {
        self.0.borrow().reads.clone()
    }

    /// Counts each write to a sector and each replacement of all changes.
    pub fn write_count(&self) -> u64 {
        self.0.borrow().write_count
    }

    /// Replaces all changes. Each sector must be in the image.
    pub(crate) fn set_changes(&self, changes: Changes) {
        let mut image = self.0.borrow_mut();
        image.changes = changes;
        image.write_count += 1;
    }

    /// The hash of the first sector and of the sectors in the file that have changes. A
    /// different file system thus has a different hash.
    pub(crate) fn hash_below(&self, changes: &Changes) -> Result<[u8; 20], StorageError> {
        let mut image = self.0.borrow_mut();
        let mut bytes = Vec::with_capacity((changes.len() + 1) * SECTOR_SIZE);
        for &number in [0].iter().chain(changes.keys()) {
            bytes.extend(image.read_file(number)?);
        }
        Ok(sha1(&bytes))
    }
}

impl Image {
    fn read_file(&mut self, number: u32) -> Result<Sector, StorageError> {
        if number >= self.sectors.count() {
            return Err(StorageError);
        }
        let mut bytes = [0; SECTOR_SIZE];
        let result = self.sectors.read(number, &mut bytes);
        result.map(|()| bytes).map_err(|_| StorageError)
    }

    fn read(&mut self, number: u32) -> Result<Sector, StorageError> {
        match self.changes.get(&number) {
            Some(bytes) => Ok(*bytes),
            None => self.read_file(number),
        }
    }
}

impl Storage for StickImage {
    fn sector_count(&self) -> u32 {
        self.0.borrow().sectors.count()
    }

    fn read_sector(&mut self, number: u32, bytes: &mut Sector) -> Result<(), StorageError> {
        let mut image = self.0.borrow_mut();
        *bytes = image.read(number)?;
        image.reads.mark(number);
        Ok(())
    }

    fn is_protected(&self) -> bool {
        false
    }

    /// The new contents stay in the memory of the program.
    fn write_sector(&mut self, number: u32, bytes: &Sector) -> Result<(), StorageError> {
        let mut image = self.0.borrow_mut();
        if image.read_file(number)? == *bytes {
            image.changes.remove(&number);
        } else {
            image.changes.insert(number, *bytes);
        }
        image.write_count += 1;
        Ok(())
    }

    fn identity(&mut self) -> Result<[u8; 20], StorageError> {
        let mut image = self.0.borrow_mut();
        let mut bytes = image.read(0)?.to_vec();
        for (number, sector) in &image.changes {
            bytes.extend(number.to_le_bytes());
            bytes.extend(sector);
        }
        Ok(sha1(&bytes))
    }
}
