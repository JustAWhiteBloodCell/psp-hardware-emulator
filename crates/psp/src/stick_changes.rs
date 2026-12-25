//! Keeps the changes to a Memory Stick in a file. See docs/formats/stick-image.md#changes

use crate::{
    kept_file::{Format, HASH_SIZE, KeptFile, Result, take},
    stick_image::{Changes, StickImage},
};
use psp_core::memory_stick::{Storage, StorageError};

const FORMAT: Format = Format {
    magic: *b"PSPMSCHG",
    version: 1,
    data: "Memory Stick changes",
};

pub struct StickChanges {
    file: KeptFile,
    image: StickImage,
}

impl StickChanges {
    /// Gives the changes in the file to the image. If the file does not exist, there are no
    /// changes yet.
    pub fn open(file: &str, image: StickImage) -> Result<Self> {
        let (file, changes) = KeptFile::open(file, FORMAT, |data| decode(data, &image))?;
        if let Some(changes) = changes {
            image.set_changes(changes);
        }
        Ok(Self { file, image })
    }

    /// The writes to the image.
    pub fn write_count(&self) -> u64 {
        self.image.write_count()
    }

    pub fn save(&self) -> Result<()> {
        self.file.save(&encode(&self.image)?)
    }
}

fn encode(image: &StickImage) -> Result<Vec<u8>> {
    let changes = image.changes();
    let mut data = image.sector_count().to_le_bytes().to_vec();
    data.extend(hash_below(image, &changes)?);
    data.extend((changes.len() as u32).to_le_bytes());
    for (number, sector) in &changes {
        data.extend(number.to_le_bytes());
        data.extend(sector);
    }
    Ok(data)
}

fn decode(mut data: &[u8], image: &StickImage) -> Result<Changes> {
    let different = "these changes are for a different Memory Stick image";
    let damaged = "the list of sectors is damaged";
    let count = take(&mut data).map(u32::from_le_bytes).ok_or(damaged)?;
    let hash: [u8; HASH_SIZE] = take(&mut data).ok_or(damaged)?;
    let changes = sectors(data).ok_or(damaged)?;
    if count != image.sector_count() {
        return Err(different.into());
    }
    if changes.keys().any(|&number| number >= count) {
        return Err(damaged.into());
    }
    if hash != hash_below(image, &changes)? {
        return Err(different.into());
    }
    Ok(changes)
}

fn hash_below(image: &StickImage, changes: &Changes) -> Result<[u8; HASH_SIZE]> {
    let hash = image.hash_below(changes);
    Ok(hash.map_err(|StorageError| "the program cannot read the Memory Stick image")?)
}

/// Each sector can be in the list only one time.
fn sectors(mut data: &[u8]) -> Option<Changes> {
    let count = u32::from_le_bytes(take(&mut data)?);
    let mut changes = Changes::new();
    for _ in 0..count {
        let number = u32::from_le_bytes(take(&mut data)?);
        if changes.insert(number, take(&mut data)?).is_some() {
            return None;
        }
    }
    data.is_empty().then_some(changes)
}
