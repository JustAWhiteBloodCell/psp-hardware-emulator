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
}

/// The drive tells the firmware about these errors. They do not stop the emulator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectorError {
    /// The disc has no sector with this number.
    Missing,
    /// The host cannot read the sector.
    Unreadable,
}
