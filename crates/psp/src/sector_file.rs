//! An image of a disc or of a stick that stays in the file of the user.

use std::{
    error::Error,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
};

/// The file is open for reads only.
pub struct SectorFile<const SIZE: usize> {
    file: File,
    count: u32,
}

impl<const SIZE: usize> SectorFile<SIZE> {
    /// `image` is the name of the image for an error.
    pub fn open(path: &str, image: &str) -> Result<Self, Box<dyn Error>> {
        let name_file = |error: io::Error| format!("{path}: {error}");
        let file = File::open(path).map_err(name_file)?;
        let size = file.metadata().map_err(name_file)?.len();
        let count = count_sectors(size, SIZE as u64)
            .ok_or_else(|| format!("{path}: {image} must have sectors of {SIZE} bytes"))?;
        Ok(Self { file, count })
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    /// The sector must be in the image.
    pub fn read(&mut self, number: u32, bytes: &mut [u8; SIZE]) -> io::Result<()> {
        let offset = u64::from(number) * SIZE as u64;
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(bytes)
    }
}

fn count_sectors(size: u64, sector: u64) -> Option<u32> {
    if size == 0 || !size.is_multiple_of(sector) {
        return None;
    }
    u32::try_from(size / sector).ok()
}
