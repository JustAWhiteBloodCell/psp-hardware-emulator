//! What the emulator does not do, although it continues. See docs/design.md.

use std::fmt;

/// The work that a device did not do, and how frequently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Warning {
    pub device: &'static str,
    pub what: &'static str,
    pub value: u32,
    pub count: u64,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.device)
    }
}

/// The warnings of one device.
#[derive(Clone, Debug)]
pub struct Warnings {
    device: &'static str,
    list: Vec<Warning>,
}

impl Warnings {
    pub fn new(device: &'static str) -> Self {
        Self {
            device,
            list: Vec::new(),
        }
    }

    pub fn add(&mut self, _what: &'static str, _value: u32) {}

    pub fn list(&self) -> &[Warning] {
        &self.list
    }
}
