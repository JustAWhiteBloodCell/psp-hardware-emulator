//! All parts of a PSP-1000. See docs/design.md.

mod dma;
mod idle;
mod saved_state;

pub use saved_state::Loaded;

use crate::{
    address::PhysAddr,
    ata::Ata,
    ata_drive::AtaDrive,
    audio::Audio,
    bus::Bus,
    buttons::{Buttons, Stick},
    clock::Clock,
    clock_generator::ClockGenerator,
    clock_ratio::ClockRatio,
    color_conversion::ColorConversion,
    cpu::{Cpu, Stop, StopCause},
    disc::Disc,
    display_timer::DisplayTimer,
    dma_controller::DmaController,
    dma_copy,
    dma_idle::IdleChannel,
    dma_to_media_engine::{self, Piece},
    fault::Fault,
    gpio::Gpio,
    graphics_engine::GraphicsEngine,
    graphics_memory::GraphicsMemory,
    i2c::I2c,
    interrupt_controller::InterruptController,
    kirk::{Kirk, keys::Keys},
    lcd_controller::LcdController,
    media_engine::MediaEngine,
    memory::{BOOT_ROM_SIZE, Memory},
    memory_controller::MemoryController,
    memory_protection::MemoryProtection,
    memory_stick::{self, MemoryStick, interface_1::Interface1},
    nand::{self, Nand, NandImage},
    processor::Processor,
    pwm::Pwm,
    scanout::Scanout,
    syscon::{self, KeptState, Syscon},
    system_registers::SystemRegisters,
    system_timers::SystemTimers,
    uart::Uart,
    umd::Umd,
    warning::Warning,
};
use std::{cell::RefCell, rc::Rc};

/// One place for this number, because a real clock can change it later.
const CYCLES_PER_STEP: u32 = 1;
/// The board of `SYSCON`. See docs/hardware/sysreg.md#memory-size-and-version
const CHIP_VERSION: u8 = 0x14;
/// Pin 4 is 0, so the boot ROM uses the NAND. See docs/hardware/gpio.md#pins
const GPIO_INPUTS: u32 = 0;
/// The first PSP-1000 board. See docs/hardware/syscon.md#emulation
const SYSCON: Syscon = Syscon {
    version: 0x0001_0600,
    build_time: *b"200409230625",
    scratchpad: [0; 32],
    parameter: [0; 8],
};
/// Guesses. The IPL needs the revision 8 or 4. See docs/hardware/i2c.md#emulation
const CLOCK_REGISTERS: [u8; 3] = [8, 0, 0];
/// The interrupt that the Media Engine sends.
const FROM_MEDIA_ENGINE: u32 = 31;
/// Each run gives the same result. See docs/hardware/kirk.md#emulation
const RANDOM_SEED: [u8; 32] = [0; 32];

pub struct Machine {
    pub cpu: Cpu,
    pub media_engine: MediaEngine,
    pub bus: Bus,
    pub nand: Nand,
    system_registers: Rc<RefCell<SystemRegisters>>,
    interrupt_controller: Rc<RefCell<InterruptController>>,
    syscon: Rc<RefCell<syscon::Port>>,
    pins: Rc<RefCell<Gpio>>,
    umd_drive: Rc<RefCell<AtaDrive>>,
    memory_stick: Rc<RefCell<MemoryStick>>,
    scanout: Rc<RefCell<Scanout>>,
    audio: Rc<RefCell<Audio>>,
    dma_controller: Rc<RefCell<DmaController>>,
    dma_to_media_engine: Rc<RefCell<dma_to_media_engine::Channel>>,
    debug_uart: Rc<RefCell<Uart>>,
    /// The last step had no change, so the interrupt controller and its signal are correct.
    /// See docs/design.md#events
    is_settled: bool,
}

impl Machine {
    /// The program selects the graphics engine, because only the program can use the GPU.
    pub fn new(
        boot_rom: [u8; BOOT_ROM_SIZE],
        nand: NandImage,
        keys: Keys,
        graphics_engine: GraphicsEngine,
    ) -> Self {
        let system_registers = shared(SystemRegisters::new(CHIP_VERSION));
        let mut bus = Bus::new(Memory::new(boot_rom));
        let pins = shared(Gpio::new(GPIO_INPUTS));
        let syscon = syscon::attach(SYSCON, pins.clone(), &mut bus);
        let nand = nand::attach(nand, &mut bus);
        let memory_stick = shared(MemoryStick::default());
        syscon
            .borrow_mut()
            .connect_memory_stick(memory_stick.clone());
        let umd_drive = shared(AtaDrive::default());
        pins.borrow_mut().connect_umd_drive(umd_drive.clone());
        let dma_to_media_engine = attach_memory_dma(&mut bus);
        let mut machine = Self {
            cpu: Cpu::new(Processor::Main),
            bus,
            nand,
            media_engine: MediaEngine::new(system_registers.clone()),
            system_registers,
            interrupt_controller: shared(InterruptController::default()),
            syscon,
            pins,
            umd_drive,
            memory_stick,
            scanout: shared(Scanout::default()),
            audio: shared(Audio::default()),
            dma_controller: shared(DmaController::default()),
            dma_to_media_engine,
            debug_uart: shared(Uart::new("debug UART")),
            is_settled: false,
        };
        machine.attach_devices(keys, graphics_engine);
        machine
    }

    fn attach_devices(&mut self, keys: Keys, graphics_engine: GraphicsEngine) {
        let bus = &mut self.bus;
        let protection = Box::new(MemoryProtection::default());
        bus.attach(PhysAddr(0x1C00_0000), 0x54, protection);
        let registers = Box::new(self.system_registers.clone());
        bus.attach(PhysAddr(0x1C10_0000), 0x100, registers);
        bus.attach(PhysAddr(0x1C20_0000), 8, Box::new(ClockRatio::default()));
        let interrupts = Box::new(self.interrupt_controller.clone());
        bus.attach(PhysAddr(0x1C30_0000), 0x30, interrupts);
        let timers = Box::new(SystemTimers::default());
        bus.attach(PhysAddr(0x1C50_0000), 0x140, timers);
        bus.attach(PhysAddr(0x1C60_0000), 0x14, Box::new(Clock::default()));
        let scanout = Box::new(self.scanout.clone());
        bus.attach(PhysAddr(0x1C80_0100), 0x14, scanout);
        let conversion = Box::new(ColorConversion::default());
        bus.attach(PhysAddr(0x1C80_0150), 0x14, conversion);
        let idle = Box::new(IdleChannel("DMA channel 3"));
        bus.attach(PhysAddr(0x1C80_01A0), 0x14, idle);
        let graphics_engine = Box::new(graphics_engine);
        bus.attach(PhysAddr(0x1D40_0000), 0x1000, graphics_engine);
        bus.attach(
            PhysAddr(0x1D50_0000),
            0x100,
            Box::<GraphicsMemory>::default(),
        );
        bus.attach(
            PhysAddr(0x1D20_0000),
            0x44,
            Box::new(self.memory_stick.clone()),
        );
        let interface_1 = Box::new(Interface1::default());
        bus.attach(PhysAddr(0x1D30_0000), 0x44, interface_1);
        bus.attach(PhysAddr(0x1D60_0000), 0x48, Box::new(Ata::default()));
        bus.attach(
            PhysAddr(0x1D70_0000),
            0x10,
            Box::new(self.umd_drive.clone()),
        );
        let umd = Box::new(Umd::new(self.umd_drive.clone()));
        bus.attach(PhysAddr(0x1DF0_0000), 0x98, umd);
        let kirk = Box::new(Kirk::new(keys, RANDOM_SEED));
        bus.attach(PhysAddr(0x1DE0_0000), 0x54, kirk);
        let memory_controller = Box::new(MemoryController::default());
        bus.attach(PhysAddr(0x1D00_0000), 0x100, memory_controller);
        bus.attach(PhysAddr(0x1E00_0000), 0x100, Box::new(self.audio.clone()));
        let dma_controller = Box::new(self.dma_controller.clone());
        bus.attach(PhysAddr(0x1C90_0000), 0x200, dma_controller);
        let i2c = Box::new(I2c::new(ClockGenerator::new(CLOCK_REGISTERS)));
        bus.attach(PhysAddr(0x1E20_0000), 0x100, i2c);
        bus.attach(PhysAddr(0x1E30_0000), 0x60, Box::new(Pwm::default()));
        let lcd = shared(LcdController::default());
        bus.attach(PhysAddr(0x1E14_0000), 0x74, Box::new(lcd.clone()));
        bus.attach(
            PhysAddr(0x1E74_0000),
            0x28,
            Box::new(DisplayTimer::new(lcd)),
        );
        let debug_uart = Box::new(self.debug_uart.clone());
        bus.attach(PhysAddr(0x1E4C_0000), 0x4C, debug_uart);
        let remote_uart = Box::new(Uart::new("remote control UART"));
        bus.attach(PhysAddr(0x1E50_0000), 0x4C, remote_uart);
    }

    /// Runs one instruction of each CPU, and then moves the time of all devices forward.
    pub fn step(&mut self) -> Result<(), Stop> {
        if !self.is_settled {
            self.cpu.set_interrupt(self.is_interrupt_active());
        }
        self.cpu.step(&mut self.bus)?;
        self.media_engine.step(&mut self.bus)?;
        self.bus.advance(CYCLES_PER_STEP);
        let has_change = self.bus.take_change();
        if has_change {
            self.move_dma_word()
                .and_then(|()| self.send_to_media_engine())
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
        self.umd_drive.borrow_mut().insert(disc);
        self.pins.borrow_mut().insert_disc();
        self.bus.find_next_event();
    }

    /// Without a call of this function, there is no stick.
    pub fn insert_memory_stick(&mut self, stick: memory_stick::Stick) {
        self.memory_stick.borrow_mut().insert(stick);
        self.system_registers.borrow_mut().insert_memory_stick();
        self.bus.find_next_event();
    }

    pub fn remove_memory_stick(&mut self) {
        self.memory_stick.borrow_mut().remove();
        self.system_registers.borrow_mut().remove_memory_stick();
        self.bus.find_next_event();
    }

    /// The drive then acts as for a disc that is not genuine.
    pub fn refuse_discs(&mut self) {
        self.umd_drive.borrow_mut().refuse_discs();
    }

    /// The firmware gets the position when it asks syscon for it.
    pub fn set_stick(&mut self, stick: Stick) {
        self.syscon.borrow_mut().set_stick(stick);
    }

    /// The firmware gets the buttons when it asks syscon for them.
    pub fn set_buttons(&mut self, buttons: Buttons) {
        self.syscon.borrow_mut().set_buttons(buttons);
    }

    /// The data that syscon keeps for the next run. See docs/formats/syscon-state.md
    pub fn syscon_state(&mut self) -> KeptState {
        self.bus.catch_up();
        self.syscon.borrow().kept_state()
    }

    /// Continues from the end of a run. Use this before the first step.
    pub fn set_syscon_state(&mut self, state: &KeptState) {
        self.syscon.borrow_mut().restore(state);
    }

    /// The bytes that the firmware sent to the debug UART after the last call.
    pub fn take_debug_text(&mut self) -> Vec<u8> {
        self.debug_uart.borrow_mut().take_output()
    }

    /// The work that the emulator did not do since the start.
    pub fn warnings(&self) -> Vec<Warning> {
        let mut warnings = self.bus.warnings();
        warnings.extend(self.media_engine.warnings());
        warnings
    }

    /// The picture as RGB bytes, or nothing if the scanout is off.
    pub fn picture(&self) -> Result<Option<Vec<u8>>, Fault> {
        let framebuffer = self.scanout.borrow().framebuffer();
        framebuffer
            .map(|framebuffer| framebuffer.rgb(&self.bus.memory))
            .transpose()
    }
}

/// The two channels have the same interrupt registers.
fn attach_memory_dma(bus: &mut Bus) -> Rc<RefCell<dma_to_media_engine::Channel>> {
    let (copy, mut interrupts) = dma_copy::new();
    let to_media_engine = shared(dma_to_media_engine::Channel::new(&mut interrupts));
    bus.attach(PhysAddr(0x1C80_0000), 0x1C, Box::new(interrupts));
    bus.attach(
        PhysAddr(0x1C80_0180),
        0x14,
        Box::new(to_media_engine.clone()),
    );
    bus.attach(PhysAddr(0x1C80_01C0), 0x14, Box::new(copy));
    to_media_engine
}

fn shared<T>(device: T) -> Rc<RefCell<T>> {
    Rc::new(RefCell::new(device))
}
