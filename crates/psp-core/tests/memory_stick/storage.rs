//! A storage in memory. A clone has the same sectors, so a test can examine them.

use psp_core::memory_stick::{Sector, Storage, StorageError};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub struct Sectors {
    data: Rc<RefCell<Vec<Sector>>>,
    pub is_protected: bool,
    /// The host cannot use this sector.
    pub damaged: Option<u32>,
}

impl Sectors {
    /// The first byte of each sector is its number, and the other bytes are 0xA5.
    pub fn new(count: u8) -> Self {
        let sector = |number| {
            let mut bytes = [0xA5; 512];
            bytes[0] = number;
            bytes
        };
        Self {
            data: Rc::new(RefCell::new((0..count).map(sector).collect())),
            is_protected: false,
            damaged: None,
        }
    }

    /// All bytes have this value.
    pub fn filled(count: usize, value: u8) -> Self {
        let sectors = Self::new(0);
        sectors.data.borrow_mut().resize(count, [value; 512]);
        sectors
    }

    pub fn set(&self, number: usize, at: usize, bytes: &[u8]) {
        self.data.borrow_mut()[number][at..at + bytes.len()].copy_from_slice(bytes);
    }

    pub fn sector(&self, number: usize) -> Sector {
        self.data.borrow()[number]
    }

    fn check(&self, number: u32) -> Result<usize, StorageError> {
        if self.damaged == Some(number) {
            Err(StorageError)
        } else {
            Ok(number as usize)
        }
    }
}

impl Storage for Sectors {
    fn sector_count(&self) -> u32 {
        self.data.borrow().len() as u32
    }

    fn read_sector(&mut self, number: u32, bytes: &mut Sector) -> Result<(), StorageError> {
        *bytes = self.sector(self.check(number)?);
        Ok(())
    }

    fn is_protected(&self) -> bool {
        self.is_protected
    }

    fn write_sector(&mut self, number: u32, bytes: &Sector) -> Result<(), StorageError> {
        let number = self.check(number)?;
        self.data.borrow_mut()[number] = *bytes;
        Ok(())
    }
}
