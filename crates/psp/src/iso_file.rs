//! A disc image that stays in the file of the user. See docs/hardware/umd.md#disc-image.

use psp_core::disc::{Disc, GAME_CODES, Region, SECTOR_SIZE, SectorError, regions_of};
use std::{
    error::Error,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
};

const SECTOR_BYTES: u64 = SECTOR_SIZE as u64;

/// The file is open for reads only.
pub struct IsoFile {
    file: File,
    sector_count: u32,
    regions: Vec<Region>,
}

impl IsoFile {
    pub fn open(path: &str) -> Result<Self, Box<dyn Error>> {
        let name_file = |error: io::Error| format!("{path}: {error}");
        let file = File::open(path).map_err(name_file)?;
        let size = file.metadata().map_err(name_file)?.len();
        let sector_count = count_sectors(size)
            .ok_or_else(|| format!("{path}: a disc image must have sectors of 2048 bytes"))?;
        Ok(Self {
            file,
            sector_count,
            regions: regions_of(&GAME_CODES),
        })
    }

    /// The file does not contain the regions. See docs/hardware/umd.md#region-codes
    pub fn set_region_codes(&mut self, codes: &[u32]) {
        self.regions = regions_of(codes);
    }

    fn read_at(&mut self, offset: u64, bytes: &mut [u8]) -> io::Result<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(bytes)
    }
}

fn count_sectors(size: u64) -> Option<u32> {
    if size == 0 || !size.is_multiple_of(SECTOR_BYTES) {
        return None;
    }
    u32::try_from(size / SECTOR_BYTES).ok()
}

impl Disc for IsoFile {
    fn regions(&self) -> Vec<Region> {
        self.regions.clone()
    }

    fn sector_count(&self) -> u32 {
        self.sector_count
    }

    fn read_sector(
        &mut self,
        number: u32,
        bytes: &mut [u8; SECTOR_SIZE],
    ) -> Result<(), SectorError> {
        if number >= self.sector_count {
            return Err(SectorError::Missing);
        }
        self.read_at(u64::from(number) * SECTOR_BYTES, bytes)
            .map_err(|_| SectorError::Unreadable)
    }
}
