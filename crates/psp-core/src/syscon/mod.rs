//! Syscon and its serial port. See docs/hardware/syscon.md.

mod chip;
mod clock;
mod kept_state;
pub(crate) mod port;
mod power;

use crate::{address::PhysAddr, bus::Bus, gpio::Gpio};
pub use chip::Syscon;
pub use kept_state::KeptState;
pub use port::Port;
pub use power::Power;
use std::{cell::RefCell, rc::Rc};

const PORT: PhysAddr = PhysAddr(0x1E58_0000);
const PORT_SIZE: u32 = 0x1000;
const PINS: PhysAddr = PhysAddr(0x1E24_0000);
const PINS_SIZE: u32 = 0x100;

/// Connect syscon to its two pins, and put the pins and the serial port on the bus.
///
/// The handle gives the buttons to syscon.
pub fn attach(chip: Syscon, gpio: Rc<RefCell<Gpio>>, bus: &mut Bus) -> Rc<RefCell<Port>> {
    let port = Rc::new(RefCell::new(Port::new(chip)));
    connect(&port, gpio, bus);
    port
}

/// The same for a port that exists already.
pub(crate) fn connect(port: &Rc<RefCell<Port>>, gpio: Rc<RefCell<Gpio>>, bus: &mut Bus) {
    gpio.borrow_mut().connect_syscon(port.clone());
    bus.attach(PORT, PORT_SIZE, Box::new(port.clone()));
    bus.attach(PINS, PINS_SIZE, Box::new(gpio));
}
