//! Syscon and its serial port. See docs/hardware/syscon.md.

use crate::{bus::Bus, gpio::Gpio};

/// The data that is different between models of the console.
pub struct Syscon {
    pub version: u32,
    /// The year, month, day, hour and minute as digits.
    pub build_time: [u8; 12],
}

/// Connect syscon to its two pins, and put the pins and the serial port on the bus.
pub fn attach(_chip: Syscon, _gpio: Gpio, _bus: &mut Bus) {}
