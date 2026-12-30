//! Makes the parts of the machine and connects them.

use super::Machine;
use crate::{
    address::PhysAddr,
    ata::Ata,
    ata_drive::AtaDrive,
    audio::Audio,
    bus::Bus,
    clock::Clock,
    clock_generator::ClockGenerator,
    clock_ratio::ClockRatio,
    color_conversion::ColorConversion,
    cpu::Cpu,
    cpu_clock::CpuClock,
    debug_chip::DebugChip,
    display_timer::DisplayTimer,
    dma_controller::{DmaController, SecondDmaController},
    dma_copy,
    dma_idle::IdleChannel,
    dma_to_media_engine,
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
    memory_stick::{MemoryStick, interface_1::Interface1},
    nand::{Nand, NandImage},
    processor::Processor,
    pwm::Pwm,
    scanout::Scanout,
    syscon::{self, Power, Syscon},
    system_registers::SystemRegisters,
    system_timers::SystemTimers,
    uart::Uart,
    umd::Umd,
    video_decoder::SharedDecoder,
    warning::Warnings,
};
use std::{cell::RefCell, rc::Rc};

/// The board of `SYSCON`. See docs/hardware/sysreg.md#memory-size-and-version
const CHIP_VERSION: u8 = 0x14;
/// Pin 4 is 0, so the boot ROM uses the NAND. Only the service mode changes it. See docs/hardware/gpio.md#pins
const GPIO_INPUTS: u32 = 0;
/// The first PSP-1000 board. See docs/hardware/syscon.md#emulation
const SYSCON: Syscon = Syscon {
    version: 0x0001_0600,
    build_time: *b"200409230625",
    pommel_version: 0x0000_0103,
    scratchpad: [0; 32],
    parameter: [0; 8],
};
/// Guesses. The IPL needs the revision 8 or 4. See docs/hardware/i2c.md#emulation
const CLOCK_REGISTERS: [u8; 3] = [8, 0, 0];
/// Each run gives the same result. See docs/hardware/kirk.md#emulation
const RANDOM_SEED: [u8; 32] = [0; 32];

/// The parts that a loss of the power does not make again. Each one has a function that removes the data
/// that needs power. See docs/design.md#sleep
#[derive(Clone)]
pub(super) struct Kept {
    /// The CPU can read it again after each start.
    boot_rom: Rc<[u8; BOOT_ROM_SIZE]>,
    nand: Nand,
    kirk: Rc<RefCell<Kirk>>,
    graphics_engine: Rc<RefCell<GraphicsEngine>>,
    pub syscon: Rc<RefCell<syscon::Port>>,
    pub umd_drive: Rc<RefCell<AtaDrive>>,
    pub memory_stick: Rc<RefCell<MemoryStick>>,
    /// An option of the user.
    pub has_busy_video_unit: bool,
    pub video_decoder: Option<SharedDecoder>,
}

impl Kept {
    pub fn new(
        boot_rom: Rc<[u8; BOOT_ROM_SIZE]>,
        nand: NandImage,
        keys: Keys,
        graphics_engine: GraphicsEngine,
    ) -> Self {
        let syscon = shared(syscon::Port::new(SYSCON));
        let memory_stick = shared(MemoryStick::default());
        syscon
            .borrow_mut()
            .connect_memory_stick(memory_stick.clone());
        let umd_drive = shared(AtaDrive::default());
        syscon.borrow_mut().connect_umd_drive(umd_drive.clone());
        Self {
            boot_rom,
            nand: Nand::new(nand),
            kirk: shared(Kirk::new(keys, RANDOM_SEED)),
            graphics_engine: shared(graphics_engine),
            syscon,
            umd_drive,
            memory_stick,
            has_busy_video_unit: false,
            video_decoder: None,
        }
    }

    /// Only syscon, the NAND, the disc and the stick keep data.
    pub fn lose_power(&self) -> Result<(), Fault> {
        self.reset_main_chip()?;
        self.syscon.borrow_mut().lose_power();
        self.umd_drive.borrow_mut().lose_power();
        self.memory_stick.borrow_mut().lose_power();
        Ok(())
    }

    /// The parts outside this chip keep their power and their data.
    /// See docs/design.md#reset-by-syscon
    pub fn reset_main_chip(&self) -> Result<(), Fault> {
        let Self {
            boot_rom: _,
            nand,
            kirk,
            graphics_engine,
            syscon,
            umd_drive: _,
            memory_stick,
            has_busy_video_unit: _,
            // The unit is new after a reset, and it then resets the decoder.
            video_decoder: _,
        } = self;
        nand.lose_power()?;
        kirk.borrow_mut().reset();
        graphics_engine.borrow_mut().lose_power();
        syscon.borrow_mut().reset();
        memory_stick.borrow_mut().reset();
        Ok(())
    }
}

impl Machine {
    /// All other parts are new.
    pub(super) fn with_parts(kept: Kept) -> Self {
        let system_registers = shared(SystemRegisters::new(CHIP_VERSION));
        let mut bus = Bus::new(Memory::new(*kept.boot_rom));
        let pins = shared(Gpio::new(GPIO_INPUTS));
        syscon::connect(&kept.syscon, pins.clone(), &mut bus);
        kept.nand.attach_to(&mut bus);
        pins.borrow_mut().connect_umd_drive(kept.umd_drive.clone());
        let (dma_to_media_engine, color_conversion) = attach_memory_dma(&mut bus);
        let mut machine = Self {
            cpu: Cpu::new(Processor::Main),
            bus,
            nand: kept.nand.clone(),
            media_engine: MediaEngine::new(system_registers.clone()),
            system_registers,
            cpu_clock: CpuClock::default(),
            clock_ratio: shared(ClockRatio::default()),
            interrupt_controller: shared(InterruptController::default()),
            pins,
            kept,
            scanout: shared(Scanout::default()),
            audio: shared(Audio::default()),
            i2c: shared(I2c::new(ClockGenerator::new(CLOCK_REGISTERS))),
            dma_controller: shared(DmaController::default()),
            dma_to_media_engine,
            color_conversion,
            debug_uart: shared(Uart::new("debug UART")),
            is_settled: false,
            power: Power::On,
            earlier_warnings: earlier_warnings(),
        };
        machine.attach_devices();
        machine.connect_media();
        machine.start_service_mode();
        if machine.kept.has_busy_video_unit {
            machine.media_engine.cpu.video_unit.keep_busy();
        }
        if let Some(decoder) = machine.kept.video_decoder.clone() {
            machine.media_engine.cpu.video_unit.connect(decoder);
        }
        machine
    }

    /// Two parts show if there is a disc and a stick.
    fn connect_media(&mut self) {
        if self.kept.umd_drive.borrow().has_disc() {
            self.pins.borrow_mut().insert_disc();
        }
        if self.kept.memory_stick.borrow().has_stick() {
            self.system_registers.borrow_mut().insert_memory_stick();
        }
        self.bus.find_next_event();
    }

    /// Has an effect only if syscon has this mode.
    pub(super) fn start_service_mode(&mut self) {
        if self.kept.syscon.borrow().has_service_mode {
            self.pins.borrow_mut().select_memory_stick();
            self.kept.memory_stick.borrow_mut().switch_on();
        }
    }

    fn attach_devices(&mut self) {
        let bus = &mut self.bus;
        let debug_chip = Box::new(DebugChip::default());
        bus.attach(PhysAddr(0x1180_0000), 4, debug_chip);
        let protection = Box::new(MemoryProtection::default());
        bus.attach(PhysAddr(0x1C00_0000), 0x80, protection);
        let registers = Box::new(self.system_registers.clone());
        bus.attach(PhysAddr(0x1C10_0000), 0x100, registers);
        bus.attach(PhysAddr(0x1C20_0000), 8, Box::new(self.clock_ratio.clone()));
        let interrupts = Box::new(self.interrupt_controller.clone());
        bus.attach(PhysAddr(0x1C30_0000), 0x30, interrupts);
        let timers = Box::new(SystemTimers::default());
        bus.attach(PhysAddr(0x1C50_0000), 0x140, timers);
        bus.attach(PhysAddr(0x1C60_0000), 0x14, Box::new(Clock::default()));
        let scanout = Box::new(self.scanout.clone());
        bus.attach(PhysAddr(0x1C80_0100), 0x14, scanout);
        let idle = Box::new(IdleChannel("DMA channel 3"));
        bus.attach(PhysAddr(0x1C80_01A0), 0x14, idle);
        let graphics_engine = Box::new(self.kept.graphics_engine.clone());
        bus.attach(PhysAddr(0x1D40_0000), 0x1000, graphics_engine);
        let graphics_memory = Box::new(GraphicsMemory::new(&bus.memory));
        bus.attach(PhysAddr(0x1D50_0000), 0x100, graphics_memory);
        bus.attach(
            PhysAddr(0x1D20_0000),
            0x44,
            Box::new(self.kept.memory_stick.clone()),
        );
        let interface_1 = Box::new(Interface1::default());
        bus.attach(PhysAddr(0x1D30_0000), 0x44, interface_1);
        bus.attach(PhysAddr(0x1D60_0000), 0x48, Box::new(Ata::default()));
        bus.attach(
            PhysAddr(0x1D70_0000),
            0x10,
            Box::new(self.kept.umd_drive.clone()),
        );
        let umd = Box::new(Umd::new(self.kept.umd_drive.clone()));
        bus.attach(PhysAddr(0x1DF0_0000), 0x98, umd);
        let kirk = Box::new(self.kept.kirk.clone());
        bus.attach(PhysAddr(0x1DE0_0000), 0x54, kirk);
        let memory_controller = Box::new(MemoryController::default());
        bus.attach(PhysAddr(0x1D00_0000), 0x100, memory_controller);
        bus.attach(PhysAddr(0x1E00_0000), 0x100, Box::new(self.audio.clone()));
        let dma_controller = Box::new(self.dma_controller.clone());
        bus.attach(PhysAddr(0x1C90_0000), 0x200, dma_controller);
        let second_dma_controller = Box::new(SecondDmaController::default());
        bus.attach(PhysAddr(0x1CA0_0000), 0x200, second_dma_controller);
        bus.attach(PhysAddr(0x1E20_0000), 0x100, Box::new(self.i2c.clone()));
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
}

/// The three channels have the same interrupt registers.
fn attach_memory_dma(
    bus: &mut Bus,
) -> (
    Rc<RefCell<dma_to_media_engine::Channel>>,
    Rc<RefCell<ColorConversion>>,
) {
    let (copy, mut interrupts) = dma_copy::new();
    let to_media_engine = shared(dma_to_media_engine::Channel::new(&mut interrupts));
    let conversion = shared(ColorConversion::new(&mut interrupts));
    bus.attach(PhysAddr(0x1C80_0120), 0x44, Box::new(conversion.clone()));
    bus.attach(PhysAddr(0x1C80_0000), 0x1C, Box::new(interrupts));
    bus.attach(
        PhysAddr(0x1C80_0180),
        0x14,
        Box::new(to_media_engine.clone()),
    );
    bus.attach(PhysAddr(0x1C80_01C0), 0x14, Box::new(copy));
    (to_media_engine, conversion)
}

fn shared<T>(device: T) -> Rc<RefCell<T>> {
    Rc::new(RefCell::new(device))
}

pub(super) fn earlier_warnings() -> Warnings {
    Warnings::new("before a loss of the power")
}
