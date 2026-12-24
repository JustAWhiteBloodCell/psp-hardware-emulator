use crate::crypto::aes::Block;
use std::fmt;

/// The keys from the file of the user. See firmware/README.md.
pub struct Keys;

/// This error does not contain the text of the line, because that can be a key.
#[derive(Debug, PartialEq, Eq)]
pub enum KeysError {
    Line(usize),
    Missing(&'static str),
}

impl Keys {
    pub fn parse(_text: &str) -> Result<Self, KeysError> {
        Ok(Self)
    }

    pub fn command_1(&self) -> &Block {
        &[0; 16]
    }

    pub fn slot(&self, _number: u8) -> Option<&Block> {
        None
    }
}

impl fmt::Display for KeysError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "keys")
    }
}

impl std::error::Error for KeysError {}
