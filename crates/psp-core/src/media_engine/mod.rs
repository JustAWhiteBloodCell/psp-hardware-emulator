//! The second CPU and its private devices. See docs/hardware/media-engine.md.

mod private_devices;
mod quiet;
mod saved_state;
mod speed;
mod view;
mod vme;

pub use view::View;

use crate::{
    address::PhysAddr,
    bus::Bus,
    cpu::{Cpu, Stop, StopCause},
    cpu_clock::Pace,
    fault::Fault,
    interrupt_controller::InterruptController,
    memory::Memory,
    processor::Processor,
    system_registers::{MediaEngineState, SystemRegisters},
    warning::Warning,
};
use private_devices::Register;
use speed::Speed;
use std::{cell::RefCell, rc::Rc};
use vme::Vme;

/// The interrupt that the main CPU sends.
const FROM_MAIN_CPU: u32 = 31;
/// For the shared RAM and the graphics memory, we do not know the answer.
const MAIN_RAM: std::ops::Range<u32> = 0x0800_0000..0x0A00_0000;

pub struct MediaEngine {
    pub cpu: Cpu,
    /// The local RAM and the devices that the main CPU cannot see.
    private: Bus,
    interrupt_controller: Rc<RefCell<InterruptController>>,
    system_registers: Rc<RefCell<SystemRegisters>>,
    vme: Vme,
    speed: Speed,
    /// The register that divides the clock.
    clock_ratio: Rc<RefCell<Register>>,
    is_in_reset: bool,
    /// The ticks that only count, if the main CPU uses no device.
    quiet_ticks: u32,
    /// The state at the start of the quiet ticks.
    is_running: bool,
}

impl MediaEngine {
    pub fn new(system_registers: Rc<RefCell<SystemRegisters>>) -> Self {
        let interrupt_controller = Rc::default();
        let mut private = Bus::new(Memory::local_ram());
        let vme = Vme::default();
        let clock_ratio =
            private_devices::attach(&mut private, &interrupt_controller, &system_registers, &vme);
        Self {
            cpu: Cpu::new(Processor::MediaEngine),
            private,
            interrupt_controller,
            system_registers,
            vme,
            speed: Speed::default(),
            clock_ratio,
            is_in_reset: false,
            quiet_ticks: 0,
            is_running: false,
        }
    }

    /// Does the work of one tick, if the main CPU permits it.
    pub fn step(&mut self, shared: &mut Bus) -> Result<(), Stop> {
        if self.quiet_ticks != 0 && !shared.has_change() {
            self.skip_quiet(1);
            return Ok(());
        }
        match self.state() {
            MediaEngineState::Running => {
                self.speed.clock.start_tick();
                self.run_instructions(shared)?;
            }
            MediaEngineState::NoClock => {}
            MediaEngineState::Reset => self.reset(),
        }
        self.find_quiet_ticks();
        Ok(())
    }

    fn find_quiet_ticks(&mut self) {
        self.is_running = self.state() == MediaEngineState::Running;
        // The machine must see each request first.
        let has_request = self.system_registers.borrow().has_request();
        self.quiet_ticks = if has_request { 0 } else { self.idle_ticks() };
    }

    /// The last tick had no instruction, and the next one also has no instruction.
    pub(crate) fn is_quiet(&self) -> bool {
        self.quiet_ticks != 0
    }

    /// The ticks that only count, if the main CPU uses no device.
    pub(crate) fn quiet_ticks(&self) -> u32 {
        self.quiet_ticks
    }

    /// The same as this number of quiet ticks. The main CPU can have changed the clock or the
    /// reset after them, so this does not look at the present state.
    pub(crate) fn skip_quiet(&mut self, ticks: u32) {
        self.quiet_ticks -= ticks;
        if self.is_running {
            self.skip_ticks(ticks);
        }
    }

    /// The next tick examines all sources again, because the main CPU used a device.
    pub(crate) fn end_quiet(&mut self) {
        self.quiet_ticks = 0;
    }

    /// How many ticks only count, if the main CPU does nothing.
    pub(crate) fn idle_ticks(&self) -> u32 {
        match self.state() {
            MediaEngineState::NoClock => u32::MAX,
            MediaEngineState::Reset if self.is_in_reset => u32::MAX,
            MediaEngineState::Reset => 0,
            MediaEngineState::Running => self.running_idle_ticks(),
        }
    }

    fn skip_ticks(&mut self, ticks: u32) {
        let instructions = self.speed.clock.skip_ticks(ticks);
        self.cpu.skip_idle(instructions);
    }

    fn running_idle_ticks(&self) -> u32 {
        self.idle_instructions()
            .map_or(0, |instructions| self.speed.clock.ticks_with(instructions))
            // The private devices get no time, so this is 0 only if the bus checks its events.
            .min(self.private.quiet_ticks())
    }

    /// It is always false if the bus checks its events.
    fn has_idle_instruction(&self) -> bool {
        self.private.quiet_ticks() != 0 && self.idle_instructions().is_some_and(|count| count != 0)
    }

    /// Nothing if the CPU has work, or if it must see new lines.
    fn idle_instructions(&self) -> Option<u32> {
        if !self.cpu.is_halted() {
            return None;
        }
        self.settled_signal()
            .map(|signal| self.cpu.idle_instructions(signal))
    }

    /// The signal of the interrupt controller, or nothing if the controller must get new lines.
    fn settled_signal(&self) -> Option<bool> {
        let controller = self.interrupt_controller.borrow();
        let is_called = self
            .system_registers
            .borrow()
            .link
            .calls(Processor::MediaEngine);
        let is_settled = !is_called && controller.has_lines(self.private.interrupts());
        is_settled.then(|| controller.is_active())
    }

    /// The same as this number of idle ticks.
    pub(crate) fn skip_idle(&mut self, ticks: u32) {
        self.quiet_ticks = self.quiet_ticks.saturating_sub(ticks);
        match self.state() {
            MediaEngineState::Running => self.skip_ticks(ticks),
            MediaEngineState::NoClock | MediaEngineState::Reset => {}
        }
    }

    pub(crate) fn check_events(&mut self, is_on: bool) {
        self.private.check_events(is_on);
    }

    fn state(&self) -> MediaEngineState {
        self.system_registers.borrow().media_engine_state()
    }

    /// The warnings of the devices that the main CPU cannot see.
    pub fn warnings(&self) -> Vec<Warning> {
        let mut warnings = self.private.warnings();
        warnings.extend_from_slice(self.cpu.video_unit.warnings());
        warnings.extend_from_slice(self.speed.warnings.list());
        warnings
    }

    /// The memory that has this address for the Media Engine.
    pub(crate) fn memory<'a>(
        &'a mut self,
        at: PhysAddr,
        shared: &'a mut Memory,
    ) -> Result<&'a mut Memory, Fault> {
        if self.has_local(at)? {
            Ok(&mut self.private.memory)
        } else {
            Ok(shared)
        }
    }

    /// The same as `memory`, but only for reads.
    pub(crate) fn memory_to_read<'a>(
        &'a self,
        at: PhysAddr,
        shared: &'a Memory,
    ) -> Result<&'a Memory, Fault> {
        if self.has_local(at)? {
            Ok(&self.private.memory)
        } else {
            Ok(shared)
        }
    }

    /// Tells if the address is in the local RAM, or in the main RAM.
    fn has_local(&self, at: PhysAddr) -> Result<bool, Fault> {
        let is_local = self.private.memory.contains(at);
        if is_local || MAIN_RAM.contains(&at.0) {
            Ok(is_local)
        } else {
            Err(Fault::Unmapped(at))
        }
    }

    /// The memory and the devices as this CPU sees them.
    pub fn view<'a>(&'a mut self, shared: &'a mut Bus) -> View<'a> {
        self.quiet_ticks = 0;
        View::new(&mut self.private, shared)
    }

    /// The reset can stay for many steps, but its work is necessary only one time.
    /// The CPU is then as after power-on. See docs/hardware/media-engine.md#emulation
    fn reset(&mut self) {
        if !self.is_in_reset {
            let mut new = Cpu::new(Processor::MediaEngine);
            // It has the option and the warnings of the run.
            std::mem::swap(&mut new.video_unit, &mut self.cpu.video_unit);
            self.cpu = new;
            self.is_in_reset = true;
        }
    }

    /// The instructions that the present tick still has.
    fn run_instructions(&mut self, shared: &mut Bus) -> Result<(), Stop> {
        while self.speed.clock.is_in_tick() {
            self.run(shared)?;
            self.speed.clock.count(1);
        }
        self.speed.set_register(self.clock_ratio.borrow().value);
        Ok(())
    }

    fn run(&mut self, shared: &mut Bus) -> Result<(), Stop> {
        // The Media Engine is halted most of the time. See docs/design.md#idle-steps
        if self.has_idle_instruction() {
            self.cpu.skip_idle(1);
            return Ok(());
        }
        self.is_in_reset = false;
        let lines = self.interrupt_lines();
        let mut controller = self.interrupt_controller.borrow_mut();
        controller.set_lines(lines);
        self.cpu.set_interrupt(controller.is_active());
        drop(controller);
        self.cpu.step(&mut View::new(&mut self.private, shared))?;
        self.run_private_devices(shared)
    }

    /// The work that a device cannot do in an access.
    fn run_private_devices(&mut self, shared: &mut Bus) -> Result<(), Stop> {
        if !self.private.take_change() {
            return Ok(());
        }
        self.run_vme_dma(&mut shared.memory)
            .and_then(|()| self.run_vme_codes(&mut shared.memory))
            .map_err(|fault| self.cpu.stop(StopCause::Fault(fault)))
    }

    fn interrupt_lines(&self) -> u64 {
        let mut registers = self.system_registers.borrow_mut();
        let is_called = registers.link.take_interrupt(Processor::MediaEngine);
        self.private.interrupts() | u64::from(is_called) << FROM_MAIN_CPU
    }
}
