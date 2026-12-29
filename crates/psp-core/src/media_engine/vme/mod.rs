//! The coprocessor for sound. See docs/hardware/vme.md

mod addresses;
mod arithmetic;
mod codes;
mod configuration;
mod control;
mod copy;
mod decode;
mod dma;
mod element;
mod fields;
mod guess;
mod lanes;
mod memory;
mod port;
mod program;
mod run;
mod sums;
mod transfer;
mod transform;

use crate::{address::PhysAddr, bus::Bus};
use codes::VmeCodes;
use configuration::Configurations;
use control::VmeControl;
use dma::VmeDma;
use memory::VmeMemory;
use std::{cell::RefCell, rc::Rc};

/// The parts that work together. The bus has the other handle of each one.
#[derive(Default)]
pub(super) struct Vme {
    memory: Rc<RefCell<VmeMemory>>,
    dma: Rc<RefCell<VmeDma>>,
    codes: Rc<RefCell<VmeCodes>>,
    configurations: Rc<RefCell<Configurations>>,
}

impl Vme {
    pub(super) fn attach(&self, bus: &mut Bus) {
        let Self {
            memory,
            dma,
            codes,
            configurations,
        } = self;
        bus.attach(
            PhysAddr(0x0400_0000),
            memory::SIZE,
            Box::new(memory.clone()),
        );
        let words = Box::new(configurations.clone());
        bus.attach(PhysAddr(0x040F_8000), configuration::SIZE, words);
        bus.attach(PhysAddr(0x040F_F000), 0x1000, Box::new(dma.clone()));
        bus.attach(PhysAddr(0x0410_0000), codes::SIZE, Box::new(codes.clone()));
        bus.attach(PhysAddr(0x1CC0_0000), 0x100, Box::new(VmeControl));
    }
}
