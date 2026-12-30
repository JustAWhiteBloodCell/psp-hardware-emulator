//! All parts of a PSP-1000. See docs/design.md.

mod dma;
mod idle;
mod parts;
mod power;
mod run;
mod saved_state;
mod speed;
mod two_cpus;

use parts::Kept;
pub use saved_state::Loaded;

use crate::{
    audio::{Audio, Sound},
    bus::Bus,
    buttons::{Buttons, Stick},
    clock_ratio::ClockRatio,
    color_conversion::ColorConversion,
    cpu::{Cpu, Stop, StopCause},
    cpu_clock::{CpuClock, Pace},
    disc::Disc,
    dma_controller::DmaController,
    dma_to_media_engine::{self, Piece},
    fault::Fault,
    gpio::Gpio,
    graphics_engine::GraphicsEngine,
    i2c::I2c,
    interrupt_controller::InterruptController,
    kirk::keys::Keys,
    media_engine::MediaEngine,
    memory::BOOT_ROM_SIZE,
    memory_stick,
    nand::{Nand, NandImage},
    processor::Processor,
    scanout::Scanout,
    syscon::{KeptState, Power},
    system_registers::SystemRegisters,
    uart::Uart,
    video_decoder::{SharedDecoder, VideoDecoder},
    warning::{Warning, Warnings},
};
use std::{cell::RefCell, rc::Rc};

/// The interrupt that the Media Engine sends.
const FROM_MEDIA_ENGINE: u32 = 31;

pub struct Machine {
    pub cpu: Cpu,
    cpu_clock: CpuClock,
    clock_ratio: Rc<RefCell<ClockRatio>>,
    pub media_engine: MediaEngine,
    pub bus: Bus,
    pub nand: Nand,
    system_registers: Rc<RefCell<SystemRegisters>>,
    interrupt_controller: Rc<RefCell<InterruptController>>,
    pins: Rc<RefCell<Gpio>>,
    kept: Kept,
    scanout: Rc<RefCell<Scanout>>,
    audio: Rc<RefCell<Audio>>,
    i2c: Rc<RefCell<I2c>>,
    dma_controller: Rc<RefCell<DmaController>>,
    dma_to_media_engine: Rc<RefCell<dma_to_media_engine::Channel>>,
    color_conversion: Rc<RefCell<ColorConversion>>,
    debug_uart: Rc<RefCell<Uart>>,
    /// The last step had no change, so the interrupt controller and its signal are correct.
    /// See docs/design.md#events
    is_settled: bool,
    /// Syscon also has it. This copy is for the speed.
    power: Power,
    /// The warnings of the parts that a loss of the power replaced.
    earlier_warnings: Warnings,
}

impl Machine {
    /// The program selects the graphics engine, because only the program can use the GPU.
    pub fn new(
        boot_rom: [u8; BOOT_ROM_SIZE],
        nand: NandImage,
        keys: Keys,
        graphics_engine: GraphicsEngine,
    ) -> Self {
        Self::with_parts(Kept::new(boot_rom.into(), nand, keys, graphics_engine))
    }

    /// Runs the instructions of one tick, and then moves the time forward by this tick.
    /// See docs/design.md#ticks
    pub fn step(&mut self) -> Result<(), Stop> {
        if !self.is_settled {
            if self.power != Power::On {
                self.wait_for_power(1);
                return Ok(());
            }
            // A tick without an instruction must also do this, because it can settle the lines.
            self.cpu.set_interrupt(self.is_interrupt_active());
        }
        self.cpu_clock.start_tick();
        if self.cpu_clock.is_in_tick() {
            self.run_instruction()?;
        }
        self.finish_tick()
    }

    fn run_instruction(&mut self) -> Result<(), Stop> {
        self.cpu.step(&mut self.bus)?;
        self.cpu_clock.count(1);
        Ok(())
    }

    /// The other instructions of the main CPU in this tick, and then the work of the other parts.
    fn finish_tick(&mut self) -> Result<(), Stop> {
        while self.cpu_clock.is_in_tick() {
            if self.bus.has_change() {
                self.handle_change()?;
                if !self.cpu_clock.is_in_tick() {
                    // Syscon stopped the main chip, so this tick has no more instructions.
                    self.wait_for_power(1);
                    return Ok(());
                }
                self.media_engine.end_quiet();
                self.cpu.set_interrupt(self.is_interrupt_active());
            }
            self.run_instruction()?;
        }
        self.media_engine.step(&mut self.bus)?;
        self.bus.advance(1);
        self.handle_change()
    }

    /// Gives the work of an access or an event to the parts that must do it.
    fn handle_change(&mut self) -> Result<(), Stop> {
        let has_change = self.bus.take_change();
        if has_change {
            if self.kept.syscon.borrow().stops_main_chip() {
                return self
                    .stop_main_chip()
                    .map_err(|fault| self.cpu.stop(StopCause::Fault(fault)));
            }
            self.find_speed();
            self.move_dma_word()
                .and_then(|()| self.send_to_media_engine())
                .and_then(|()| self.convert_colors())
                .map_err(|fault| self.cpu.stop(StopCause::Fault(fault)))?;
        }
        // The Media Engine can send a request with no access to the shared bus.
        let is_new = has_change || !self.media_engine.is_quiet() && self.has_request();
        if is_new || !self.is_settled {
            self.settle();
            self.is_settled = !is_new && !self.bus.checks_events();
        }
        Ok(())
    }

    /// Gives the lines to the interrupt controller, and does a reset of the CPU.
    fn settle(&mut self) {
        let lines = self.interrupt_lines();
        self.interrupt_controller.borrow_mut().set_lines(lines);
        if self.system_registers.borrow_mut().take_cpu_reset() {
            self.bus.memory.hide_boot_rom();
            self.cpu.reset();
        }
    }

    /// The DMA channel uses the addresses of the Media Engine.
    fn send_to_media_engine(&mut self) -> Result<(), Fault> {
        let pieces = self.dma_to_media_engine.borrow_mut().take_pieces();
        pieces.iter().try_for_each(|Piece { at, data }| {
            let memory = &mut self.bus.memory;
            let place = self.media_engine.memory(*at, memory)?;
            place.slice_mut(*at, data.len())?.copy_from_slice(data);
            Ok(())
        })
    }

    /// The picture buffers have the addresses of the Media Engine.
    fn convert_colors(&mut self) -> Result<(), Fault> {
        let Some(conversion) = self.color_conversion.borrow_mut().take_conversion() else {
            return Ok(());
        };
        let shared = &self.bus.memory;
        let lines = conversion.convert(|at| self.media_engine.memory_to_read(at, shared))?;
        conversion.write(&lines, &mut self.bus.memory)
    }

    fn interrupt_lines(&self) -> u64 {
        let mut registers = self.system_registers.borrow_mut();
        let is_called = registers.link.take_interrupt(Processor::Main);
        drop(registers);
        self.bus.interrupts() | u64::from(is_called) << FROM_MEDIA_ENGINE
    }

    /// The check does each step and looks at all devices after it. This is the slow reference.
    /// A debug build does it from the start. See docs/design.md#idle-steps
    pub fn check_events(&mut self, is_on: bool) {
        self.bus.check_events(is_on);
        self.media_engine.check_events(is_on);
    }

    /// The signal from the interrupt controller to the CPU.
    pub fn is_interrupt_active(&self) -> bool {
        self.interrupt_controller.borrow().is_active()
    }

    /// The firmware sees the disc through a pin. See docs/hardware/umd.md#disc
    pub fn insert_disc(&mut self, disc: Box<dyn Disc>) {
        self.kept.umd_drive.borrow_mut().insert(disc);
        self.pins.borrow_mut().insert_disc();
        self.bus.find_next_event();
    }

    pub fn remove_disc(&mut self) {
        self.kept.umd_drive.borrow_mut().remove();
        self.pins.borrow_mut().remove_disc();
        self.bus.find_next_event();
    }

    /// Without a call of this function, there is no stick.
    pub fn insert_memory_stick(&mut self, stick: memory_stick::Stick) {
        self.kept.memory_stick.borrow_mut().insert(stick);
        self.system_registers.borrow_mut().insert_memory_stick();
        self.bus.find_next_event();
    }

    pub fn remove_memory_stick(&mut self) {
        self.kept.memory_stick.borrow_mut().remove();
        self.system_registers.borrow_mut().remove_memory_stick();
        self.bus.find_next_event();
    }

    /// The boot ROM then starts from the Memory Stick. Only tests use it, before the first step.
    /// See docs/hardware/syscon.md#service-mode
    pub fn use_service_mode(&mut self) {
        self.kept.syscon.borrow_mut().has_service_mode = true;
        self.start_service_mode();
    }

    /// The drive then acts as for a disc that is not genuine.
    pub fn refuse_discs(&mut self) {
        self.kept.umd_drive.borrow_mut().refuse_discs();
    }

    /// See docs/hardware/media-engine.md#option-for-the-video-unit
    pub fn keep_video_unit_busy(&mut self) {
        self.kept.has_busy_video_unit = true;
        self.media_engine.cpu.video_unit.keep_busy();
    }

    /// Without a call of this function, the first picture of a video stops the machine.
    pub fn connect_video_decoder(&mut self, decoder: impl VideoDecoder + 'static) {
        let decoder: SharedDecoder = Rc::new(RefCell::new(decoder));
        self.kept.video_decoder = Some(decoder.clone());
        self.media_engine.cpu.video_unit.connect(decoder);
    }

    /// The firmware gets the position when it asks syscon for it.
    pub fn set_stick(&mut self, stick: Stick) {
        self.kept.syscon.borrow_mut().set_stick(stick);
    }

    /// The firmware gets the buttons when it asks syscon for them. The power switch also
    /// starts a console without power.
    pub fn set_buttons(&mut self, buttons: Buttons) {
        let mut syscon = self.kept.syscon.borrow_mut();
        syscon.set_buttons(buttons);
        self.power = syscon.power();
    }

    pub fn power(&self) -> Power {
        self.power
    }

    /// The data that syscon keeps for the next run. See docs/formats/syscon-state.md
    pub fn syscon_state(&mut self) -> KeptState {
        self.bus.catch_up();
        self.kept.syscon.borrow().kept_state()
    }

    /// Counts the changes of the firmware to this data, but not the clock that runs. A saved state
    /// does not have this number.
    pub fn syscon_write_count(&self) -> u64 {
        self.kept.syscon.borrow().write_count()
    }

    /// Continues from the end of a run. Use this before the first step.
    pub fn set_syscon_state(&mut self, state: &KeptState) {
        self.kept.syscon.borrow_mut().restore(state);
    }

    /// The bytes that the firmware sent to the debug UART after the last call.
    pub fn take_debug_text(&mut self) -> Vec<u8> {
        self.debug_uart.borrow_mut().take_output()
    }

    /// The sound after the last call. It is not a part of the saved state.
    pub fn take_sound(&mut self) -> Sound {
        self.audio.borrow_mut().take_sound()
    }

    /// The level code of the left and the right speaker. Nothing is silence.
    /// See docs/hardware/i2c.md#audio-codec
    pub fn sound_levels(&self) -> [Option<u8>; 2] {
        self.i2c.borrow().sound_levels()
    }

    /// The work that the emulator did not do since the start.
    pub fn warnings(&self) -> Vec<Warning> {
        let mut warnings = self.part_warnings();
        warnings.extend_from_slice(self.earlier_warnings.list());
        warnings
    }

    fn part_warnings(&self) -> Vec<Warning> {
        let mut warnings = self.bus.warnings();
        warnings.extend_from_slice(self.cpu.vfpu.warnings());
        warnings.extend(self.media_engine.warnings());
        warnings
    }

    /// Asks the renderer to show the present picture without the memory. If the result is `false`,
    /// use `picture`. See docs/design.md#screen-image
    pub fn show_picture(&self) -> Result<bool, Fault> {
        let framebuffer = self.scanout.borrow().framebuffer();
        framebuffer.map_or(Ok(false), |picture| self.bus.memory.show(&picture))
    }

    /// The picture as RGB bytes, or nothing if the scanout is off.
    pub fn picture(&self) -> Result<Option<Vec<u8>>, Fault> {
        let framebuffer = self.scanout.borrow().framebuffer();
        framebuffer
            .map(|framebuffer| framebuffer.rgb(&self.bus.memory))
            .transpose()
    }
}
