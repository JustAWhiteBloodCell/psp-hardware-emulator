use crate::crypto::aes::Block;
use std::{collections::BTreeMap, fmt};

const SLOTS: u8 = 0x80;

/// The keys from the file of the user. See firmware/README.md.
pub struct Keys {
    command_1: Block,
    slots: BTreeMap<u8, Block>,
    certificates: Certificates,
}

/// How command 18 examines a certificate. See docs/hardware/kirk.md#emulation
pub enum Certificates {
    NoKey,
    /// The key of one console.
    Key(Block),
    /// The user selected this. No hardware does it.
    AcceptEach,
}

/// This error does not contain the text of the line, because that can be a key.
#[derive(Debug, PartialEq, Eq)]
pub enum KeysError {
    Line(usize),
    Missing(&'static str),
}

impl Keys {
    pub fn parse(text: &str) -> Result<Self, KeysError> {
        let mut command_1 = None;
        let mut slots = BTreeMap::new();
        let mut certificate = None;
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let error = KeysError::Line(index + 1);
            let Some((name, value)) = line.split_once('=') else {
                return Err(error);
            };
            let name = name.trim();
            if is_for_other_tools(name) {
                continue;
            }
            let Some(key) = parse_block(value.trim()) else {
                return Err(error);
            };
            let old = match (name, parse_slot(name)) {
                ("kirk1", _) => command_1.replace(key),
                ("kirk18", _) => certificate.replace(key),
                (_, Some(slot)) => slots.insert(slot, key),
                _ => return Err(error),
            };
            if old.is_some() {
                return Err(error);
            }
        }
        let command_1 = command_1.ok_or(KeysError::Missing("kirk1"))?;
        Ok(Self {
            command_1,
            slots,
            certificates: certificate.map_or(Certificates::NoKey, Certificates::Key),
        })
    }

    pub fn command_1(&self) -> &Block {
        &self.command_1
    }

    pub fn certificates(&self) -> &Certificates {
        &self.certificates
    }

    pub fn accept_each_certificate(&mut self) {
        self.certificates = Certificates::AcceptEach;
    }

    pub fn slot(&self, number: u8) -> Option<&Block> {
        self.slots.get(&number)
    }
}

fn is_for_other_tools(name: &str) -> bool {
    name == "kirk1-ecdsa" || name.starts_with("module-")
}

fn parse_slot(name: &str) -> Option<u8> {
    let slot = u8::from_str_radix(name.strip_prefix("kirk7-")?, 16).ok()?;
    (slot < SLOTS).then_some(slot)
}

fn parse_block(text: &str) -> Option<Block> {
    let is_hex = text.len() == 32 && text.bytes().all(|c| c.is_ascii_hexdigit());
    let value = is_hex.then(|| u128::from_str_radix(text, 16).ok())??;
    Some(value.to_be_bytes())
}

impl fmt::Display for KeysError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Line(number) => write!(f, "line {number} of the key file is incorrect"),
            Self::Missing(name) => write!(f, "the key file does not contain {name}"),
        }
    }
}

impl std::error::Error for KeysError {}
