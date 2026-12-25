//! The stick makes its volume empty. It keeps the partition and the boot sector, because they
//! are also its attributes. See docs/hardware/memory-stick-media.md#format.

use super::{
    fat_volume::{Kind, LONG_ENTRIES, Volume, long},
    storage::{SECTOR_SIZE, Sector, Storage, StorageError},
};
use std::ops::Range;

/// The first sector of the partition, in the MBR.
const PARTITION_START: usize = 0x1BE + 8;
/// This entry of FAT32 ends a chain of clusters.
const LAST: [u8; 4] = 0x0FFF_FFFF_u32.to_le_bytes();
/// The information sector of FAT32 has this text immediately before the two numbers.
const INFORMATION_TEXT: &[u8] = b"rrAa";
const INFORMATION: usize = 484;
const FREE_CLUSTERS: Range<usize> = 488..496;

pub(super) enum FormatError {
    Storage,
    NoVolume,
}

impl From<StorageError> for FormatError {
    fn from(_: StorageError) -> Self {
        Self::Storage
    }
}

pub(super) fn format(storage: &mut dyn Storage) -> Result<(), FormatError> {
    let volume = find_volume(storage)?.ok_or(FormatError::NoVolume)?;
    volume.clear_fats(storage)?;
    for number in volume.root {
        storage.write_sector(number, &[0; SECTOR_SIZE])?;
    }
    match volume.kind {
        Kind::Fat12 | Kind::Fat16 => {}
        Kind::Fat32 { information, .. } => forget_free_clusters(storage, information)?,
    }
    Ok(())
}

fn find_volume(storage: &mut dyn Storage) -> Result<Option<Volume>, StorageError> {
    let mut sector = [0; SECTOR_SIZE];
    storage.read_sector(0, &mut sector)?;
    let (start, end) = (long(&sector, PARTITION_START), storage.sector_count());
    if start == 0 || start >= end {
        return Ok(None);
    }
    storage.read_sector(start, &mut sector)?;
    Ok(Volume::new(&sector, start, end))
}

/// The numbers are only a help. This value tells that nobody knows them.
fn forget_free_clusters(storage: &mut dyn Storage, number: u32) -> Result<(), StorageError> {
    let mut sector = [0; SECTOR_SIZE];
    storage.read_sector(number, &mut sector)?;
    if sector[INFORMATION..].starts_with(INFORMATION_TEXT) {
        sector[FREE_CLUSTERS].fill(0xFF);
        storage.write_sector(number, &sector)?;
    }
    Ok(())
}

impl Volume {
    fn clear_fats(&self, storage: &mut dyn Storage) -> Result<(), StorageError> {
        for fat in 0..self.fats {
            let first = self.first_fat + fat * self.fat_sectors;
            for number in 0..self.fat_sectors {
                storage.write_sector(first + number, &self.empty_fat_sector(number))?;
            }
        }
        Ok(())
    }

    /// The first two entries have no cluster. The root folder of FAT32 uses one cluster.
    fn empty_fat_sector(&self, number: u32) -> Sector {
        let mut sector = [0; SECTOR_SIZE];
        if number == 0 {
            match self.kind {
                Kind::Fat12 => sector[..3].fill(0xFF),
                Kind::Fat16 => sector[..4].fill(0xFF),
                Kind::Fat32 { .. } => {
                    sector[..4].copy_from_slice(&LAST);
                    sector[4..8].copy_from_slice(&LAST);
                }
            }
            sector[0] = self.media;
        }
        if let Kind::Fat32 { root, .. } = self.kind
            && number == root / LONG_ENTRIES
        {
            let at = 4 * (root % LONG_ENTRIES) as usize;
            sector[at..at + 4].copy_from_slice(&LAST);
        }
        sector
    }
}
