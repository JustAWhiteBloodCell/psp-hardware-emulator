use crate::crypto::{
    aes::Block,
    ecdsa::{Group, PublicKey},
};
use std::{collections::BTreeMap, fmt};

const SLOTS: u8 = 0x80;

/// An invented key, and not the key of a real console. See docs/hardware/kirk.md#key-of-the-console
pub const CONSOLE: Block = *b"INVENTED CONSOLE";

/// The keys from the file of the user. See firmware/README.md.
pub struct Keys {
    command_1: Block,
    signature: Option<PublicKey>,
    curve: Option<Group>,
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
        let mut signature = None;
        let mut curve = None;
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
            let value = value.trim();
            if name == "kirk1-ecdsa" {
                let key = parse_bytes(value).and_then(|bytes| PublicKey::parse(&bytes));
                if key.is_none() || signature.is_some() {
                    return Err(error);
                }
                signature = key;
                continue;
            }
            if name == "kirk17-curve" {
                let group = parse_bytes(value).and_then(|bytes| Group::parse(&bytes));
                if group.is_none() || curve.is_some() {
                    return Err(error);
                }
                curve = group;
                continue;
            }
            let Some(key) = parse_bytes(value) else {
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
            signature,
            curve,
            slots,
            certificates: certificate.map_or(Certificates::NoKey, Certificates::Key),
        })
    }

    pub fn command_1(&self) -> &Block {
        &self.command_1
    }

    /// It examines the signatures of command 1.
    pub fn signature(&self) -> Option<&PublicKey> {
        self.signature.as_ref()
    }

    /// Command 17 gets the public point from the program, and not from the key file.
    pub fn curve(&self) -> Option<&Group> {
        self.curve.as_ref()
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
    name.starts_with("module-") || name.starts_with("psar-names-")
}

fn parse_slot(name: &str) -> Option<u8> {
    let slot = u8::from_str_radix(name.strip_prefix("kirk7-")?, 16).ok()?;
    (slot < SLOTS).then_some(slot)
}

fn parse_bytes<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digits = text.as_bytes();
    if digits.len() != 2 * N {
        return None;
    }
    let mut bytes = [0; N];
    for (byte, [high, low]) in bytes.iter_mut().zip(digits.as_chunks().0) {
        *byte = digit(*high)? << 4 | digit(*low)?;
    }
    Some(bytes)
}

fn digit(character: u8) -> Option<u8> {
    char::from(character).to_digit(16).map(|digit| digit as u8)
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
