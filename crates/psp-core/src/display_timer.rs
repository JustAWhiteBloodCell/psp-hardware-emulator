//! Peripheral timer 1 counts the lines of the LCD. See docs/hardware/display.md#display-timer.

use crate::{device::Device, fault::Fault, lcd_controller::LcdController, memory::Memory};
use std::{cell::RefCell, rc::Rc};

const DEVICE: &str = "display timer";

pub struct DisplayTimer;

impl DisplayTimer {
    pub fn new(_lcd: Rc<RefCell<LcdController>>) -> Self {
        Self
    }
}

impl Device for DisplayTimer {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(unknown_register(offset))
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
