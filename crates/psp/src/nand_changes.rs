//! Keeps the changes to the NAND in a file. See docs/formats/nand-changes.md

use console_files::kept_file::{Format, HASH_SIZE, KeptFile, Result, take};
use psp_core::{
    crypto::sha1::sha1,
    nand::{ChangedPage, PAGE_SIZE},
};
use std::fs;

const FORMAT: Format = Format {
    magic: *b"PSPNANDC",
    version: 1,
    data: "NAND changes",
};
type Hash = [u8; HASH_SIZE];

pub struct NandChanges {
    file: KeptFile,
    image: Hash,
    pages: Vec<ChangedPage>,
}

impl NandChanges {
    /// If the file does not exist, there are no changes yet.
    pub fn open(file: &str, image: &str) -> Result<Self> {
        let image = sha1(&fs::read(image).map_err(|error| format!("{image}: {error}"))?);
        let (file, pages) = KeptFile::open(file, FORMAT, |data| decode(data, &image))?;
        let pages = pages.unwrap_or_default();
        Ok(Self { file, image, pages })
    }

    /// The changes at the start of the run.
    pub fn pages(&self) -> &[ChangedPage] {
        &self.pages
    }

    pub fn save(&self, pages: &[ChangedPage]) -> Result<()> {
        self.file.save(&encode(pages, &self.image))
    }
}

fn encode(pages: &[ChangedPage], image: &Hash) -> Vec<u8> {
    let mut data = image.to_vec();
    data.extend((pages.len() as u32).to_le_bytes());
    for page in pages {
        data.extend(page.number().to_le_bytes());
        data.extend(page.bytes());
    }
    data
}

fn decode(mut data: &[u8], image: &Hash) -> Result<Vec<ChangedPage>> {
    if take(&mut data) != Some(*image) {
        return Err("these changes are for a different NAND image".into());
    }
    pages(data).ok_or("the list of pages is damaged".into())
}

fn pages(mut data: &[u8]) -> Option<Vec<ChangedPage>> {
    let count = u32::from_le_bytes(take(&mut data)?);
    let pages = (0..count)
        .map(|_| {
            let number = u32::from_le_bytes(take(&mut data)?);
            ChangedPage::new(number, take::<PAGE_SIZE>(&mut data)?)
        })
        .collect::<Option<_>>()?;
    data.is_empty().then_some(pages)
}
