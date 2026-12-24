//! Syscon and its serial port. See docs/hardware/syscon.md.

mod chip;
mod port;

use crate::{address::PhysAddr, bus::Bus, gpio::Gpio};
pub use chip::Syscon;
pub(crate) use port::Port;
use std::{cell::RefCell, rc::Rc};

const PORT: PhysAddr = PhysAddr(0x1E58_0000);
const PORT_SIZE: u32 = 0x1000;
const PINS: PhysAddr = PhysAddr(0x1E24_0000);
const PINS_SIZE: u32 = 0x100;

/// Connect syscon to its two pins, and put the pins and the serial port on the bus.
pub fn attach(chip: Syscon, mut gpio: Gpio, bus: &mut Bus) {
    let port = Rc::new(RefCell::new(Port::new(chip)));
    gpio.connect_syscon(port.clone());
    bus.attach(PORT, PORT_SIZE, Box::new(port));
    bus.attach(PINS, PINS_SIZE, Box::new(gpio));
}
