//! The second CPU and its private devices. See docs/hardware/media-engine.md.

mod private_devices;
mod view;
mod vme;
mod vme_dma;

pub use view::View;

use crate::{
    address::PhysAddr,
    bus::Bus,
    cpu::{Cpu, Stop},
    interrupt_controller::InterruptController,
    memory::Memory,
    processor::Processor,
    system_registers::{MediaEngineState, SystemRegisters},
    warning::Warning,
};
use std::{cell::RefCell, rc::Rc};
use vme_dma::VmeDma;

/// The interrupt that the main CPU sends.
const FROM_MAIN_CPU: u32 = 31;

pub struct MediaEngine {
    pub cpu: Cpu,
    /// The local RAM and the devices that the main CPU cannot see.
    private: Bus,
    interrupt_controller: Rc<RefCell<InterruptController>>,
    vme_dma: Rc<RefCell<VmeDma>>,
    system_registers: Rc<RefCell<SystemRegisters>>,
    is_in_reset: bool,
}

impl MediaEngine {
    pub fn new(system_registers: Rc<RefCell<SystemRegisters>>) -> Self {
        let interrupt_controller = Rc::default();
        let mut private = Bus::new(Memory::local_ram());
        let vme_dma: Rc<RefCell<VmeDma>> = Rc::default();
        private.attach(PhysAddr(0x040F_F000), 0x1000, Box::new(vme_dma.clone()));
        private_devices::attach(&mut private, &interrupt_controller, &system_registers);
        Self {
            cpu: Cpu::new(Processor::MediaEngine),
            private,
            interrupt_controller,
            vme_dma,
            system_registers,
            is_in_reset: false,
        }
    }

    /// Runs one instruction, if the main CPU permits it.
    pub fn step(&mut self, shared: &mut Bus) -> Result<(), Stop> {
        let state = self.system_registers.borrow().media_engine_state();
        match state {
            MediaEngineState::Running => self.run(shared),
            MediaEngineState::NoClock => Ok(()),
            MediaEngineState::Reset => {
                self.reset();
                Ok(())
            }
        }
    }

    /// The warnings after the last call.
    pub fn take_warnings(&mut self) -> Vec<Warning> {
        self.vme_dma.borrow_mut().take_warnings()
    }

    /// The memory and the devices as this CPU sees them.
    pub fn view<'a>(&'a mut self, shared: &'a mut Bus) -> View<'a> {
        View::new(&mut self.private, shared)
    }

    /// The reset can stay for many steps, but its work is necessary only one time.
    fn reset(&mut self) {
        if !self.is_in_reset {
            self.cpu.reset();
            self.is_in_reset = true;
        }
    }

    fn run(&mut self, shared: &mut Bus) -> Result<(), Stop> {
        self.is_in_reset = false;
        let lines = self.interrupt_lines();
        let mut controller = self.interrupt_controller.borrow_mut();
        controller.set_lines(lines);
        self.cpu.set_interrupt(controller.is_active());
        drop(controller);
        self.cpu.step(&mut View::new(&mut self.private, shared))
    }

    fn interrupt_lines(&self) -> u64 {
        let mut registers = self.system_registers.borrow_mut();
        let is_called = registers.link.take_interrupt(Processor::MediaEngine);
        self.private.interrupts() | u64::from(is_called) << FROM_MAIN_CPU
    }
}
