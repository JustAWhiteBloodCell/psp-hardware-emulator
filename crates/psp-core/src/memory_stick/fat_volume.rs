//! Finds the parts of a FAT volume from its boot sector.
//! See docs/hardware/memory-stick-media.md#format.

use super::storage::{SECTOR_SIZE, Sector};
use std::ops::Range;

const BYTES_IN_SECTOR: usize = 11;
const SECTORS_IN_CLUSTER: usize = 13;
const RESERVED: usize = 14;
const FATS: usize = 16;
const ROOT_ENTRIES: usize = 17;
const SMALL_COUNT: usize = 19;
const MEDIA: usize = 21;
const FAT_SIZE: usize = 22;
const LARGE_COUNT: usize = 32;
const FAT32_SIZE: usize = 36;
const ROOT_CLUSTER: usize = 44;
const INFORMATION: usize = 48;
const SIGNATURE: usize = 510;

const ENTRIES_IN_SECTOR: u64 = (SECTOR_SIZE / 32) as u64;
/// The clusters 0 and 1 do not exist.
const FIRST_CLUSTER: u32 = 2;
/// With fewer clusters, the volume is FAT12. The driver of 1.50 uses the same limit.
const FEWEST_FAT16: u64 = 4086;
/// The number of entries of FAT32 in a sector.
pub(super) const LONG_ENTRIES: u32 = (SECTOR_SIZE / 4) as u32;

pub(super) enum Kind {
    Fat12,
    Fat16,
    /// The cluster of the root folder, and the information sector.
    Fat32 {
        root: u32,
        information: u32,
    },
}

/// The sector numbers start at the first sector of the stick.
pub(super) struct Volume {
    pub(super) kind: Kind,
    pub(super) media: u8,
    pub(super) first_fat: u32,
    pub(super) fats: u32,
    pub(super) fat_sectors: u32,
    pub(super) root: Range<u32>,
}

/// The numbers of the boot sector. The sector numbers start at the boot sector.
struct Numbers<'a> {
    boot: &'a Sector,
    fat_sectors: u32,
    /// The sectors after the FATs. In FAT32 there is no root folder here.
    root: u64,
    data: u64,
    cluster: u64,
    clusters: u64,
}

impl Volume {
    /// Gives nothing if the numbers do not agree.
    pub(super) fn new(boot: &Sector, start: u32, end_of_stick: u32) -> Option<Self> {
        let numbers = Numbers::new(boot, end_of_stick.checked_sub(start)?)?;
        // Each sector of the volume is inside the stick.
        let at = |offset: u64| start + offset as u32;
        let (kind, root) = if short(boot, FAT_SIZE) == 0 {
            let (root, first) = numbers.long_root()?;
            let information = at(short(boot, INFORMATION).into());
            let sectors = at(first)..at(first + numbers.cluster);
            (Kind::Fat32 { root, information }, sectors)
        } else {
            let is_small = numbers.clusters < FEWEST_FAT16;
            let kind = if is_small { Kind::Fat12 } else { Kind::Fat16 };
            (kind, at(numbers.root)..at(numbers.data))
        };
        Some(Self {
            kind,
            media: boot[MEDIA],
            first_fat: at(short(boot, RESERVED).into()),
            fats: boot[FATS].into(),
            fat_sectors: numbers.fat_sectors,
            root,
        })
    }
}

impl<'a> Numbers<'a> {
    fn new(boot: &'a Sector, limit: u32) -> Option<Self> {
        let fat_sectors = first_used(short(boot, FAT_SIZE), long(boot, FAT32_SIZE));
        let sectors = first_used(short(boot, SMALL_COUNT), long(boot, LARGE_COUNT));
        if !has_known_form(boot) || fat_sectors == 0 || sectors > limit {
            return None;
        }
        let entries = u64::from(short(boot, ROOT_ENTRIES));
        let fats = u64::from(boot[FATS]) * u64::from(fat_sectors);
        let root = u64::from(short(boot, RESERVED)) + fats;
        let data = root + entries.div_ceil(ENTRIES_IN_SECTOR);
        let cluster = u64::from(boot[SECTORS_IN_CLUSTER]);
        let clusters = u64::from(sectors).checked_sub(data)?.checked_div(cluster)?;
        Some(Self {
            boot,
            fat_sectors,
            root,
            data,
            cluster,
            clusters,
        })
    }

    /// The cluster of the root folder of FAT32, and its first sector.
    fn long_root(&self) -> Option<(u32, u64)> {
        let root = long(self.boot, ROOT_CLUSTER);
        let index = u64::from(root.checked_sub(FIRST_CLUSTER)?);
        let has_entry = root / LONG_ENTRIES < self.fat_sectors;
        let has_information = short(self.boot, INFORMATION) < short(self.boot, RESERVED);
        let is_known = index < self.clusters && has_entry && has_information;
        is_known.then(|| (root, self.data + index * self.cluster))
    }
}

fn has_known_form(boot: &Sector) -> bool {
    matches!(boot[0], 0xE9 | 0xEB)
        && boot[SIGNATURE..] == [0x55, 0xAA]
        && usize::from(short(boot, BYTES_IN_SECTOR)) == SECTOR_SIZE
        && short(boot, RESERVED) > 0
        && matches!(boot[FATS], 1 | 2)
}

/// A number has two places. The larger one is only for values that do not fit in the other.
fn first_used(small: u16, large: u32) -> u32 {
    if small == 0 { large } else { small.into() }
}

fn short(bytes: &Sector, at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

pub(super) fn long(bytes: &Sector, at: usize) -> u32 {
    u32::from(short(bytes, at)) | u32::from(short(bytes, at + 2)) << 16
}
