//! The user area of a stick. See docs/hardware/memory-stick-media.md#storage.

pub const SECTOR_SIZE: usize = 512;
pub type Sector = [u8; SECTOR_SIZE];

/// A source of sectors. The program supplies it, because this crate opens no files. Without
/// its own functions for a write, a storage is protected.
pub trait Storage {
    fn sector_count(&self) -> u32;

    /// After an error, the contents of `bytes` have no meaning.
    fn read_sector(&mut self, number: u32, bytes: &mut Sector) -> Result<(), StorageError>;

    /// The guest sees the protection, and it then does not write.
    fn is_protected(&self) -> bool {
        true
    }

    fn write_sector(&mut self, _number: u32, _bytes: &Sector) -> Result<(), StorageError> {
        Err(StorageError)
    }
}

/// The host cannot read or write the sector. The stick tells the firmware about it, and the
/// emulator does not stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageError;
