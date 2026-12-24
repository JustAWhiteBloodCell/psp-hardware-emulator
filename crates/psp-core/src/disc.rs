//! The disc that the UMD drive reads. See docs/hardware/umd.md#disc-image.

pub const SECTOR_SIZE: usize = 2048;

/// A source of sectors. The program supplies it, because this crate opens no files.
pub trait Disc {
    fn sector_count(&self) -> u32;

    /// After an error, the contents of `bytes` have no meaning.
    fn read_sector(
        &mut self,
        number: u32,
        bytes: &mut [u8; SECTOR_SIZE],
    ) -> Result<(), SectorError>;

    /// An image has no region codes, so by default it has all of them.
    fn regions(&self) -> Vec<Region> {
        regions_of(&ALL_CODES)
    }
}

/// The driver compares it with the console. See docs/hardware/umd.md#authentication
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub code: u32,
    pub flags: u32,
}

/// See docs/hardware/umd.md#region-codes
pub const ALL_CODES: [u32; 16] = [
    0x02,
    0x0F,
    0x12,
    0x1F,
    0x22,
    0x2F,
    0x32,
    0x3F,
    0x42,
    0x4F,
    0x1000_000F,
    0x1000_001F,
    0x1000_002F,
    0x1000_003F,
    0x1000_004F,
    0x2000_000F,
];
const IS_AREA: u32 = 1 << 31;
/// Each disc needs this pair and one pair of an area.
const LAST: Region = Region { code: 1, flags: 0 };

/// The regions of a disc for these codes only.
pub fn regions_of(codes: &[u32]) -> Vec<Region> {
    let areas = codes.iter().map(|&code| Region {
        code,
        flags: IS_AREA,
    });
    areas.chain([LAST]).collect()
}

/// The drive tells the firmware about these errors. They do not stop the emulator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectorError {
    /// The disc has no sector with this number.
    Missing,
    /// The host cannot read the sector.
    Unreadable,
}
