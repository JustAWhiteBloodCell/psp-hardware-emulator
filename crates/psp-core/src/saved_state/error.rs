use crate::fault::Fault;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StateError {
    /// The file is not a saved state, or its bytes changed.
    Damaged,
    /// The version of the file structure.
    Format(u32),
    /// The state is for a different NAND image.
    Image,
    /// The state needs a different boot ROM, because the CPU can read it.
    BootRom,
    /// The memory did not get the pixels of the renderer.
    WriteBack(Fault),
    /// This device has no code for its state yet.
    NotWritten(&'static str),
    /// Two sections have this name.
    Repeated(String),
    /// No part of this machine has this name.
    Unknown(String),
    Absent(String),
    Version {
        section: String,
        found: u32,
        known: u32,
    },
    TooShort(String),
    TooLong(String),
    Invalid {
        section: String,
        what: &'static str,
    },
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Damaged => f.write_str("this is not a saved state, or it is damaged"),
            Self::Format(version) => write!(f, "the file has the unknown format {version}"),
            Self::Image => f.write_str("the state is for a different NAND image"),
            Self::BootRom => {
                f.write_str("the state is for a different boot ROM, and the CPU still uses it")
            }
            Self::WriteBack(fault) => write!(f, "the memory is not complete: {fault}"),
            Self::NotWritten(device) => {
                write!(f, "the emulator cannot save the state of {device} yet")
            }
            Self::Repeated(name) => write!(f, "there are two sections with the name {name}"),
            Self::Unknown(name) => write!(f, "this machine has no part with the name {name}"),
            Self::Absent(section) => write!(f, "there is no state of {section}"),
            Self::Version {
                section,
                found,
                known,
            } => write!(
                f,
                "the state of {section} has version {found}, but this program needs version {known}"
            ),
            Self::TooShort(section) => write!(f, "the state of {section} is too short"),
            Self::TooLong(section) => write!(f, "the state of {section} is too long"),
            Self::Invalid { section, what } => {
                write!(f, "the state of {section} has an incorrect value: {what}")
            }
        }
    }
}

impl std::error::Error for StateError {}
