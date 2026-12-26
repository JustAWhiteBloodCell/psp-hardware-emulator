//! A disc image that stays in the file of the user. See docs/hardware/umd.md#disc-image.

use console_files::{read_map::ReadMap, sector_file::SectorFile};
use psp_core::disc::{Disc, GAME_CODES, Region, SECTOR_SIZE, SectorError, regions_of};
use std::{cell::RefCell, error::Error, rc::Rc};

/// All clones use the same open file.
#[derive(Clone)]
pub struct IsoFile {
    sectors: Rc<RefCell<SectorFile<SECTOR_SIZE>>>,
    reads: Rc<RefCell<ReadMap>>,
    regions: Vec<Region>,
}

impl IsoFile {
    pub fn open(path: &str) -> Result<Self, Box<dyn Error>> {
        let sectors = SectorFile::open(path, "a disc image")?;
        Ok(Self {
            reads: Rc::new(RefCell::new(ReadMap::new(sectors.count()))),
            sectors: Rc::new(RefCell::new(sectors)),
            regions: regions_of(&GAME_CODES),
        })
    }

    /// The sectors that the guest read from all clones.
    pub fn reads(&self) -> ReadMap {
        self.reads.borrow().clone()
    }

    /// The file does not contain the regions. See docs/hardware/umd.md#region-codes
    pub fn set_region_codes(&mut self, codes: &[u32]) {
        self.regions = regions_of(codes);
    }
}

impl Disc for IsoFile {
    fn regions(&self) -> Vec<Region> {
        self.regions.clone()
    }

    fn sector_count(&self) -> u32 {
        self.sectors.borrow().count()
    }

    fn read_sector(
        &mut self,
        number: u32,
        bytes: &mut [u8; SECTOR_SIZE],
    ) -> Result<(), SectorError> {
        let mut sectors = self.sectors.borrow_mut();
        if number >= sectors.count() {
            return Err(SectorError::Missing);
        }
        sectors
            .read(number, bytes)
            .map_err(|_| SectorError::Unreadable)?;
        self.reads.borrow_mut().mark(number);
        Ok(())
    }
}
