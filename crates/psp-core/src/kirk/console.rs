//! The commands with the key of one console. See docs/hardware/kirk.md#key-of-the-console
use super::{
    commands::{Job, Outcome, slot},
    keys::CONSOLE,
    unsupported,
};
use crate::{
    crypto::{
        aes::{Aes128, BLOCK_SIZE},
        cmac::xor,
    },
    fault::Fault,
};

const KEY_OF_CONSOLE: u32 = 0x100;

impl Job<'_> {
    pub(super) fn encrypt_for_console(&mut self) -> Result<Outcome, Fault> {
        self.examine_console_header(5, slot::ENCRYPT)?;
        if self.random.is_none() {
            return Ok(Outcome::NoSeed);
        }
        let size = self.word(slot::DATA_SIZE)?;
        if size == 0 {
            return Ok(Outcome::NoData);
        }
        let header = self.input(0, slot::HEADER_SIZE)?.to_vec();
        self.output(0, &header)?;
        self.output(slot::MODE, &slot::DECRYPT.to_le_bytes())?;
        let aes = Aes128::new(&CONSOLE);
        let mut previous = [0; BLOCK_SIZE];
        for at in (0..size).step_by(BLOCK_SIZE) {
            let at = slot::HEADER_SIZE.wrapping_add(at);
            previous = aes.encrypt(xor(self.block(at)?, previous));
            self.output(at, &previous)?;
        }
        Ok(Outcome::Success)
    }

    pub(super) fn decrypt_for_console(&mut self) -> Result<Outcome, Fault> {
        self.examine_console_header(8, slot::DECRYPT)?;
        match self.word(slot::DATA_SIZE)? {
            0 => Ok(Outcome::NoData),
            size => self.decrypt(&CONSOLE, slot::HEADER_SIZE, size),
        }
    }

    fn examine_console_header(&mut self, command: u32, expected: u32) -> Result<(), Fault> {
        let mode = self.word(slot::MODE)?;
        if mode != expected {
            return Err(unsupported("mode for the key of the console", mode));
        }
        let key = self.word(slot::KEY)?;
        if key != KEY_OF_CONSOLE {
            return Err(unsupported("number for the key of the console", key));
        }
        let size = self.word(slot::DATA_SIZE)?;
        if !(size as usize).is_multiple_of(BLOCK_SIZE) {
            return Err(unsupported("size for the key of the console", size));
        }
        self.warnings.add(
            "used the artificial key of the console for command",
            command,
        );
        Ok(())
    }
}
