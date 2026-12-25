//! What the emulator does not do, although it continues. See docs/design.md.

use crate::saved_state::{Section, StateError, Value};

use std::{borrow::Cow, fmt};

/// The entries of one device, without the last entry for all others.
const MAXIMUM: usize = 32;
const FULL: &str = "more warnings than the list can keep, the last value is";

/// The work that a device did not do, and how frequently.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub device: &'static str,
    /// Text of the code, or text from a saved state.
    pub what: Cow<'static, str>,
    pub value: u32,
    pub count: u64,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} {:#x}", self.device, self.what, self.value)?;
        if self.count > 1 {
            write!(f, " ({} times)", self.count)?;
        }
        Ok(())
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

    /// Equal warnings use one entry. If the list is full, one last entry counts all others.
    pub fn add(&mut self, what: impl Into<Cow<'static, str>>, value: u32) {
        self.add_number(what.into(), value, 1);
    }

    /// Keeps the warning of a part that does not exist now.
    pub(crate) fn add_earlier(&mut self, warning: &Warning) {
        let Warning {
            device,
            what,
            value,
            count,
        } = warning;
        self.add_number(format!("{device}: {what}").into(), *value, *count);
    }

    fn add_number(&mut self, what: Cow<'static, str>, value: u32, count: u64) {
        let is_equal = |old: &&mut Warning| old.what == what && old.value == value;
        if let Some(old) = self.list.iter_mut().find(is_equal) {
            old.count += count;
        } else if let Some(last) = self.list.get_mut(MAXIMUM) {
            last.value = value;
            last.count += count;
        } else {
            let is_full = self.list.len() == MAXIMUM;
            self.list.push(Warning {
                device: self.device,
                what: if is_full { FULL.into() } else { what },
                value,
                count,
            });
        }
    }

    pub fn list(&self) -> &[Warning] {
        &self.list
    }
}

impl Value for Warnings {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { device, list } = self;
        section.list_of(list, MAXIMUM + 1, || Warning {
            device,
            what: "".into(),
            value: 0,
            count: 0,
        })
    }
}

impl Value for Warning {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            // The list has it.
            device: _,
            what,
            value,
            count,
        } = self;
        section.text(what)?;
        section.value(value)?;
        section.value(count)
    }
}
