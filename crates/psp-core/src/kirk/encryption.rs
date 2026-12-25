//! The encryption of the commands 4 and 5. See docs/hardware/kirk.md#data-layout-of-command-4

use super::{
    commands::{Job, Outcome, slot},
    unsupported,
};
use crate::{
    crypto::{
        aes::{Aes128, BLOCK_SIZE, Block},
        cmac::xor,
    },
    fault::Fault,
};

/// The other slots are only for command 7.
const ENCRYPTION_SLOTS: u8 = 0x40;

impl Job<'_> {
    pub(super) fn encrypt_with_slot(&mut self) -> Result<Outcome, Fault> {
        let [slot, key_type, ..] = self.word(slot::KEY)?.to_le_bytes();
        if self.word(slot::MODE)? != slot::ENCRYPT || key_type & slot::KEY_TYPE != 0 {
            return Ok(Outcome::IncorrectMode);
        }
        if self.random.is_none() {
            return Ok(Outcome::NoSeed);
        }
        let size = self.word(slot::DATA_SIZE)?;
        if size == 0 {
            return Ok(Outcome::NoData);
        }
        if slot >= ENCRYPTION_SLOTS {
            return Ok(Outcome::IncorrectEncryptionSlot);
        }
        // A console fills the last block with random numbers.
        if !(size as usize).is_multiple_of(BLOCK_SIZE) {
            return Err(unsupported("size for command 4", size));
        }
        let key = self.slot_key(slot)?;
        self.encrypt(&key, size)
    }

    /// Write the input of the opposite command. The output can be on top of the input.
    pub(super) fn encrypt(&mut self, key: &Block, size: u32) -> Result<Outcome, Fault> {
        let header = self.input(0, slot::HEADER_SIZE)?.to_vec();
        self.output(0, &header)?;
        self.output(slot::MODE, &slot::DECRYPT.to_le_bytes())?;
        let aes = Aes128::new(key);
        let mut previous = [0; BLOCK_SIZE];
        for at in (0..size).step_by(BLOCK_SIZE) {
            let at = slot::HEADER_SIZE.wrapping_add(at);
            previous = aes.encrypt(xor(self.block(at)?, previous));
            self.output(at, &previous)?;
        }
        Ok(Outcome::Success)
    }
}
