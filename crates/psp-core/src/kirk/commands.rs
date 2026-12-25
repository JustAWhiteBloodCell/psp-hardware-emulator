use super::{
    keys::{Certificates, Keys},
    signature::{DATA, HEADER, Place, Signer},
    unsupported,
};
use crate::{
    address::PhysAddr,
    crypto::{
        aes::{Aes128, BLOCK_SIZE, Block},
        cmac::{cmac, xor},
        sha1::sha1,
    },
    fault::Fault,
    memory::Memory,
    warning::Warnings,
};

/// The values of the result register.
#[derive(Clone, Copy)]
pub enum Outcome {
    Success = 0x0,
    IncorrectMode = 0x2,
    IncorrectHeader = 0x3,
    IncorrectData = 0x4,
    IncorrectSignature = 0x5,
    NoSeed = 0xC,
    IncorrectEncryptionSlot = 0xE,
    IncorrectSlot = 0xF,
    NoData = 0x10,
}

/// One command with its input and output addresses.
pub struct Job<'a> {
    pub keys: &'a Keys,
    pub random_seed: &'a [u8; 32],
    pub random: &'a mut Option<[u8; 20]>,
    pub source: PhysAddr,
    pub target: PhysAddr,
    pub memory: &'a mut Memory,
    pub warnings: &'a mut Warnings,
}

/// The header of command 1. See docs/hardware/kirk.md#data-layout-of-command-1
mod signed {
    pub const MODE: u32 = 0x60;
    pub const SIGNATURE_MODE: u32 = 0x64;
    pub const ERASE: u32 = 0x68;
    pub const DATA_SIZE: u32 = 0x70;
    pub const DATA_OFFSET: u32 = 0x74;
    pub const HEADER_SIZE: u32 = 0x90;
    /// The part of the header that the signatures include.
    pub const INFO_SIZE: u32 = HEADER_SIZE - MODE;
}

/// The header of the commands 4, 5, 7 and 8. See docs/hardware/kirk.md#data-layout-of-command-7
pub(super) mod slot {
    pub const MODE: u32 = 0x00;
    pub const KEY: u32 = 0x0C;
    pub const DATA_SIZE: u32 = 0x10;
    pub const HEADER_SIZE: u32 = 0x14;
    pub const ENCRYPT: u32 = 4;
    pub const DECRYPT: u32 = 5;
    /// The bits of the byte after the slot.
    pub const KEY_TYPE: u8 = 3;
}

/// The input of command 17. See docs/hardware/kirk.md#data-layout-of-command-17
mod check {
    pub const PUBLIC_POINT: u32 = 0x00;
    pub const HASH: u32 = 0x28;
    pub const SIGNATURE: u32 = 0x3C;
}

/// The CMAC is after this number of bytes. See docs/hardware/kirk.md#data-layout-of-command-18
const CERTIFICATE_SIZE: u32 = 0xA8;

const ERASE_INPUT: u32 = 1;
const ECDSA: u32 = 1;

impl Job<'_> {
    pub fn run(&mut self, command: u32) -> Result<Outcome, Fault> {
        match command {
            1 => self.decrypt_signed(),
            4 => self.encrypt_with_slot(),
            5 => self.encrypt_for_console(),
            7 => self.decrypt_with_slot(),
            8 => self.decrypt_for_console(),
            11 => self.hash(),
            14 => self.random_number(),
            15 => self.seed(),
            17 => self.examine_signature(),
            18 => self.examine_certificate(),
            _ => Err(unsupported("command", command)),
        }
    }

    fn decrypt_signed(&mut self) -> Result<Outcome, Fault> {
        if self.word(signed::MODE)? != 1 {
            return Ok(Outcome::IncorrectMode);
        }
        let size = self.word(signed::DATA_SIZE)?;
        let offset = self.word(signed::DATA_OFFSET)?;
        if size == 0 {
            return Ok(Outcome::NoData);
        }

        let mut master = Cbc::new(self.keys.command_1());
        let data_key = master.decrypt(self.block(0)?);
        let signature_mode = self.word(signed::SIGNATURE_MODE)?;
        let signer = if signature_mode & ECDSA == 0 {
            Signer::Cmac(master.decrypt(self.block(BLOCK_SIZE as u32)?))
        } else {
            let key = self.keys.signature();
            let missing = "no key kirk1-ecdsa for the signature mode";
            Signer::Ecdsa(key.ok_or_else(|| unsupported(missing, signature_mode))?)
        };
        if !self.has_signature(&signer, HEADER, signed::INFO_SIZE)? {
            return Ok(Outcome::IncorrectHeader);
        }
        // The ROM of KIRK also ignores an overflow of these sizes.
        let after_header = align(offset.wrapping_add(size));
        let signed_size = after_header.wrapping_add(signed::INFO_SIZE);
        if !self.has_signature(&signer, DATA, signed_size)? {
            if self.word(signed::ERASE)? & ERASE_INPUT != 0 {
                let full_size = after_header.wrapping_add(signed::HEADER_SIZE);
                self.memory
                    .slice_mut(self.source, full_size as usize)?
                    .fill(0);
            }
            return Ok(Outcome::IncorrectData);
        }
        self.decrypt(&data_key, signed::HEADER_SIZE.wrapping_add(offset), size)
    }

    /// The two signatures start at the mode word.
    fn has_signature(&self, signer: &Signer<'_>, place: Place, size: u32) -> Result<bool, Fault> {
        let data = self.input(signed::MODE, size)?;
        Ok(match signer {
            Signer::Cmac(key) => cmac(key, data) == self.block(place.cmac)?,
            Signer::Ecdsa(key) => key.accepts(&sha1(data), &self.array(place.ecdsa)?),
        })
    }

    fn decrypt_with_slot(&mut self) -> Result<Outcome, Fault> {
        let [slot, key_type, ..] = self.word(slot::KEY)?.to_le_bytes();
        if self.word(slot::MODE)? != slot::DECRYPT || key_type & slot::KEY_TYPE != 0 {
            return Ok(Outcome::IncorrectMode);
        }
        let size = self.word(slot::DATA_SIZE)?;
        if size == 0 {
            return Ok(Outcome::NoData);
        }
        if slot >= 0x80 {
            return Ok(Outcome::IncorrectSlot);
        }
        let key = self.slot_key(slot)?;
        self.decrypt(&key, slot::HEADER_SIZE, size)
    }

    pub(super) fn slot_key(&self, slot: u8) -> Result<Block, Fault> {
        let key = self.keys.slot(slot).copied();
        key.ok_or_else(|| unsupported("missing key", slot.into()))
    }

    fn hash(&mut self) -> Result<Outcome, Fault> {
        let size = self.word(0)?;
        if size == 0 {
            return Ok(Outcome::NoData);
        }
        let hash = sha1(self.input(4, size)?);
        self.output(0, &hash)?;
        Ok(Outcome::Success)
    }

    /// The input is a counter of 8 bytes and a seed of 20 bytes. The output seed is only
    /// the XOR value. See docs/hardware/kirk.md#emulation
    fn seed(&mut self) -> Result<Outcome, Fault> {
        let counter = u64::from_be_bytes(self.array(0)?).wrapping_add(1);
        let mut seed: [u8; 20] = self.array(8)?;
        for (byte, random) in seed.iter_mut().zip(sha1(self.random_seed)) {
            *byte ^= random;
        }
        self.output(0, &counter.to_be_bytes())?;
        self.output(8, &seed)?;
        *self.random = Some(seed);
        Ok(Outcome::Success)
    }

    /// The algorithm is our own. See docs/hardware/kirk.md#emulation
    fn random_number(&mut self) -> Result<Outcome, Fault> {
        let Some(last) = *self.random else {
            return Ok(Outcome::NoSeed);
        };
        let next = sha1(&last);
        self.output(0, &next)?;
        *self.random = Some(next);
        Ok(Outcome::Success)
    }

    /// See docs/hardware/kirk.md#data-layout-of-command-17
    fn examine_signature(&mut self) -> Result<Outcome, Fault> {
        let missing = "no key kirk17-curve for the command";
        let curve = self.keys.curve().ok_or_else(|| unsupported(missing, 17))?;
        let hash = self.array(check::HASH)?;
        let signature = self.array(check::SIGNATURE)?;
        let key = curve.public_key(&self.array(check::PUBLIC_POINT)?);
        Ok(if key.is_some_and(|key| key.accepts(&hash, &signature)) {
            Outcome::Success
        } else {
            Outcome::IncorrectSignature
        })
    }

    fn examine_certificate(&mut self) -> Result<Outcome, Fault> {
        let data = self.input(0, CERTIFICATE_SIZE)?;
        let expected = self.block(CERTIFICATE_SIZE)?;
        let (is_correct, warning) = match self.keys.certificates() {
            Certificates::Key(key) => (cmac(key, data) == expected, None),
            Certificates::NoKey => (
                false,
                Some("the emulated console has no key for a certificate, command"),
            ),
            Certificates::AcceptEach => (
                true,
                Some("accepted a certificate and did not examine it, command"),
            ),
        };
        if let Some(warning) = warning {
            self.warnings.add(warning, 18);
        }
        Ok(if is_correct {
            Outcome::Success
        } else {
            Outcome::IncorrectSignature
        })
    }

    /// Work in blocks from the start, because the output can be on top of the input.
    pub(super) fn decrypt(&mut self, key: &Block, start: u32, size: u32) -> Result<Outcome, Fault> {
        let mut cbc = Cbc::new(key);
        for at in (0..size).step_by(BLOCK_SIZE) {
            let plain = cbc.decrypt(self.block(start.wrapping_add(at))?);
            let count = (size - at).min(BLOCK_SIZE as u32) as usize;
            self.output(at, &plain[..count])?;
        }
        Ok(Outcome::Success)
    }

    pub(super) fn input(&self, offset: u32, size: u32) -> Result<&[u8], Fault> {
        let at = PhysAddr(self.source.0.wrapping_add(offset));
        self.memory.slice(at, size as usize)
    }

    fn array<const N: usize>(&self, offset: u32) -> Result<[u8; N], Fault> {
        let mut data = [0; N];
        data.copy_from_slice(self.input(offset, N as u32)?);
        Ok(data)
    }

    pub(super) fn block(&self, offset: u32) -> Result<Block, Fault> {
        self.array(offset)
    }

    pub(super) fn word(&self, offset: u32) -> Result<u32, Fault> {
        self.array(offset).map(u32::from_le_bytes)
    }

    pub(super) fn output(&mut self, offset: u32, data: &[u8]) -> Result<(), Fault> {
        let at = PhysAddr(self.target.0.wrapping_add(offset));
        self.memory.slice_mut(at, data.len())?.copy_from_slice(data);
        Ok(())
    }
}

/// CBC decryption with a first IV of zero.
struct Cbc {
    aes: Aes128,
    previous: Block,
}

impl Cbc {
    fn new(key: &Block) -> Self {
        Self {
            aes: Aes128::new(key),
            previous: [0; BLOCK_SIZE],
        }
    }

    fn decrypt(&mut self, block: Block) -> Block {
        let plain = xor(self.aes.decrypt(block), self.previous);
        self.previous = block;
        plain
    }
}

fn align(size: u32) -> u32 {
    size.wrapping_add(15) & !15
}
