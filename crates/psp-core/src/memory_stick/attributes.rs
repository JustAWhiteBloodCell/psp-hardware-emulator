//! Makes the attribute area from the storage, because an image of a stick does not have it.
//! See docs/hardware/memory-stick-media.md#attributes.

use super::storage::{SECTOR_SIZE, Sector, Storage, StorageError};

/// The driver accepts no contents after this sector.
pub(super) const SECTORS: u32 = 64;

const SIGNATURE: [u8; 2] = [0xA5, 0xC3];
const COUNT: usize = 0x04;
const ENTRIES: usize = 0x10;
const ENTRY_SIZE: usize = 12;
/// The lowest address that the driver accepts.
const CONTENTS: usize = 0x1A0;

const INFORMATION_SIZE: usize = 0x60;
const PRO_CLASS: u8 = 2;

const PARTITION: usize = 0x1BE;
const PARTITION_SIZE: usize = 0x10;
/// The first sector, inside the partition entry.
const FIRST_SECTOR: usize = 8;
/// The size of a FAT in the boot sector. It is 0 for FAT32.
const FAT_SIZE: usize = 0x16;

const USUAL_BLOCK: u16 = 32;
const LARGEST_BLOCK: u16 = 1 << 15;

/// The size of a stick as a number of blocks.
#[derive(Clone, Copy)]
pub(super) struct Geometry {
    block_sectors: u16,
    blocks: u16,
}

impl Geometry {
    /// Gives nothing if no block size has this number of sectors as its result.
    pub(super) fn new(sectors: u32) -> Option<Self> {
        let larger = (0..=LARGEST_BLOCK.ilog2()).map(|shift| 1 << shift);
        let usual = larger.clone().filter(|&size| size >= USUAL_BLOCK);
        let small = larger.rev().filter(|&size| size < USUAL_BLOCK);
        usual.chain(small).find_map(|block_sectors| {
            let is_exact = sectors.is_multiple_of(block_sectors.into());
            let blocks = u16::try_from(sectors / u32::from(block_sectors)).ok()?;
            is_exact.then_some(Self {
                block_sectors,
                blocks,
            })
        })
    }

    /// All other bytes are 0. Thus the stick has no serial number.
    fn information(self) -> [u8; INFORMATION_SIZE] {
        let mut bytes = [0; INFORMATION_SIZE];
        bytes[0] = PRO_CLASS;
        let numbers = [
            (0x02, self.block_sectors),
            (0x04, self.blocks),
            (0x06, self.blocks),
            (0x2C, SECTOR_SIZE as u16),
        ];
        for (at, number) in numbers {
            put(&mut bytes, at, &number.to_be_bytes());
        }
        bytes
    }
}

/// One sector of the area.
pub(super) fn read(
    storage: &mut dyn Storage,
    geometry: Geometry,
    number: u32,
) -> Result<Sector, StorageError> {
    let mut main = [0; SECTOR_SIZE];
    if storage.sector_count() > 0 {
        storage.read_sector(0, &mut main)?;
    }
    let partition = &main[PARTITION..PARTITION + PARTITION_SIZE];
    let boot = boot_sector(storage, partition)?;
    let (identifier, size) = if boot[FAT_SIZE..FAT_SIZE + 2] == [0, 0] {
        (0x22, 0x60)
    } else {
        (0x21, 0x40)
    };
    let area = area(&[
        (0x10, &geometry.information()),
        (0x20, partition),
        (identifier, &boot[..size]),
    ]);
    // The other sectors have no contents.
    let sector = area.as_chunks().0.get(number as usize);
    Ok(sector.copied().unwrap_or([0; SECTOR_SIZE]))
}

/// The first sector of the partition. Outside the stick, it is empty.
fn boot_sector(storage: &mut dyn Storage, partition: &[u8]) -> Result<Sector, StorageError> {
    let mut bytes = [0; SECTOR_SIZE];
    let first = partition[FIRST_SECTOR..].first_chunk();
    let first = first.map_or(u32::MAX, |first| u32::from_le_bytes(*first));
    if first < storage.sector_count() {
        storage.read_sector(first, &mut bytes)?;
    }
    Ok(bytes)
}

fn area(contents: &[(u8, &[u8])]) -> [u8; 2 * SECTOR_SIZE] {
    let mut area = [0; 2 * SECTOR_SIZE];
    put(&mut area, 0, &SIGNATURE);
    area[COUNT] = contents.len() as u8;
    let mut address = CONTENTS;
    for (index, (identifier, bytes)) in contents.iter().enumerate() {
        let entry = ENTRIES + index * ENTRY_SIZE;
        put(&mut area, entry, &(address as u32).to_be_bytes());
        put(&mut area, entry + 4, &(bytes.len() as u32).to_be_bytes());
        area[entry + 8] = *identifier;
        put(&mut area, address, bytes);
        address += bytes.len();
    }
    area
}

fn put(area: &mut [u8], at: usize, bytes: &[u8]) {
    area[at..at + bytes.len()].copy_from_slice(bytes);
}
