//! The disc of a run. See docs/hardware/umd.md#disc-image

use crate::{
    iso_file::IsoFile,
    slot::{Removals, Slot},
};
use std::error::Error;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Default)]
pub struct Options<'a> {
    pub file: Option<&'a str>,
    /// The disc has all codes of a game if this is empty.
    region_codes: Vec<u32>,
    pub refuses: bool,
    pub removals: Removals,
}

impl Options<'_> {
    pub fn add_region_code(&mut self, code: &str) -> Result<()> {
        self.region_codes.push(parse_region_code(code)?);
        Ok(())
    }

    /// Finds options that need a different one.
    pub fn examine(&self) -> Result<()> {
        if self.file.is_none() && !self.region_codes.is_empty() {
            return Err("--disc-region needs --disc".into());
        }
        if self.file.is_none() && !self.removals.is_empty() {
            return Err("--remove-disc needs --disc".into());
        }
        Ok(())
    }

    /// The slot is empty until its first frame.
    pub fn slot(&self) -> Result<Slot<IsoFile>> {
        Ok(Slot::new(self.open()?, self.removals.clone()))
    }

    fn open(&self) -> Result<Option<IsoFile>> {
        let Some(file) = self.file else {
            return Ok(None);
        };
        let mut disc = IsoFile::open(file)?;
        if !self.region_codes.is_empty() {
            disc.set_region_codes(&self.region_codes);
        }
        Ok(Some(disc))
    }
}

/// Each disc has code 1 already.
fn parse_region_code(text: &str) -> Result<u32> {
    text.strip_prefix("0x")
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .filter(|code| *code > 1)
        .ok_or_else(|| {
            format!("the region code is {text}, but it must be from 0x2 to 0xFFFFFFFF").into()
        })
}
