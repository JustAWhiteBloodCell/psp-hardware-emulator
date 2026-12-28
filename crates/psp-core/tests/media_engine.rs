use psp_core::{
    access::Access,
    address::{PhysAddr, VirtAddr},
    bus::Bus,
    fault::Fault,
    media_engine::MediaEngine,
    memory::Memory,
    memory_protection::MemoryProtection,
    system_registers::SystemRegisters,
};
use std::{cell::RefCell, rc::Rc};

const MAIN_RAM: PhysAddr = PhysAddr(0x0800_0000);
const INTERRUPT: PhysAddr = PhysAddr(0x1C10_0044);
const SEMAPHORE: PhysAddr = PhysAddr(0x1C10_0048);
const RESET: PhysAddr = PhysAddr(0x1C10_004C);
const CLOCK: PhysAddr = PhysAddr(0x1C10_0050);
const FLAGS: PhysAddr = PhysAddr(0x1C30_0004);
const MASK: PhysAddr = PhysAddr(0x1C30_0008);
const CLOCK_ON: u32 = 1;
const IN_RESET: u32 = 1 << 2;
const RESET_VECTOR: VirtAddr = VirtAddr(0xBFC0_0000);

struct Chip {
    engine: MediaEngine,
    bus: Bus,
}

impl Chip {
    /// The boot ROM contains only `nop`.
    fn new() -> Self {
        let registers = Rc::new(RefCell::new(SystemRegisters::new(0x14)));
        let mut bus = Bus::new(Memory::new([0; 0x1000]));
        bus.attach(PhysAddr(0x1C10_0000), 0x100, Box::new(registers.clone()));
        let protection = Box::<MemoryProtection>::default();
        bus.attach(PhysAddr(0x1C00_0000), 0x48, protection);
        Self {
            engine: MediaEngine::new(registers),
            bus,
        }
    }

    fn read(&mut self, at: PhysAddr) -> Result<u32, Fault> {
        self.engine.view(&mut self.bus).read32(at)
    }

    fn write(&mut self, at: PhysAddr, value: u32) -> Result<(), Fault> {
        self.engine.view(&mut self.bus).write32(at, value)
    }

    fn step(&mut self) {
        self.engine.step(&mut self.bus).unwrap();
    }

    fn pc_after_a_step(&mut self) -> VirtAddr {
        self.step();
        self.engine.cpu.pc()
    }
}

#[test]
fn the_two_cpus_share_the_main_ram() {
    let mut chip = Chip::new();
    chip.write(MAIN_RAM, 0x1234_5678).unwrap();
    assert_eq!(chip.bus.read32(MAIN_RAM), Ok(0x1234_5678));
}

#[test]
fn the_local_ram_has_2_mib_and_is_private() {
    let mut chip = Chip::new();
    let scratchpad = PhysAddr(0x0001_0000);
    chip.bus.write32(scratchpad, 1).unwrap();
    for at in [PhysAddr(0), scratchpad, PhysAddr(0x001F_FFFC)] {
        assert_eq!(chip.read(at), Ok(0), "{at}");
        assert_eq!(chip.write(at, 2), Ok(()), "{at}");
        assert_eq!(chip.read(at), Ok(2), "{at}");
    }
    assert_eq!(chip.bus.read32(scratchpad), Ok(1));
    let end = PhysAddr(0x0020_0000);
    assert_eq!(chip.read(end), Err(Fault::Unmapped(end)));
}

#[test]
fn the_local_ram_accepts_each_width() {
    let mut chip = Chip::new();
    let mut view = chip.engine.view(&mut chip.bus);
    view.write8(PhysAddr(4), 0x11).unwrap();
    view.write16(PhysAddr(6), 0x3322).unwrap();
    assert_eq!(view.read8(PhysAddr(7)), Ok(0x33));
    assert_eq!(view.read16(PhysAddr(4)), Ok(0x11));
    assert_eq!(view.read32(PhysAddr(4)), Ok(0x3322_0011));
}

/// We do not know if this CPU can use it. The first addresses are the memory of the VME.
#[test]
fn the_graphics_memory_is_a_fault() {
    let mut chip = Chip::new();
    for at in [0x0402_8000, 0x041F_FFFC, 0x0420_0000, 0x047F_FFFC].map(PhysAddr) {
        assert_eq!(chip.read(at), Err(Fault::Unmapped(at)));
        assert_eq!(chip.write(at, 0), Err(Fault::Unmapped(at)));
    }
}

#[test]
fn the_private_registers_do_not_change_the_main_cpu() {
    let mut chip = Chip::new();
    let protection = PhysAddr(0x1C00_0000);
    chip.bus.write32(protection, 0xCCCC_CCCC).unwrap();
    chip.bus.write32(CLOCK, 0x0000_608F).unwrap();
    chip.write(protection, 0).unwrap();
    for value in [0x07, 0x27] {
        chip.write(CLOCK, value).unwrap();
        assert_eq!(chip.read(CLOCK), Ok(value));
    }
    assert_eq!(chip.bus.read32(protection), Ok(0xCCCC_CCCC));
    assert_eq!(chip.bus.read32(CLOCK), Ok(0x0000_608F));
}

#[test]
fn the_clock_frequency_keeps_its_two_fields() {
    let mut chip = Chip::new();
    let frequency = PhysAddr(0x1C20_0000);
    chip.write(frequency, 0x0001_0002).unwrap();
    assert_eq!(chip.read(frequency), Ok(0x0001_0002));
    // The exception handler of 2.50 writes this value.
    chip.write(frequency, 0xBC20_0020).unwrap();
    assert_eq!(chip.read(frequency), Ok(0x0020_0020));
    assert!(chip.write(frequency, 0xBC20_0021).is_err());
    assert!(chip.write(frequency, 1 << 9).is_err());
}

#[test]
fn the_semaphore_knows_which_cpu_writes() {
    let mut chip = Chip::new();
    chip.write(SEMAPHORE, 2).unwrap();
    assert_eq!(chip.bus.read32(SEMAPHORE), Ok(2));
    chip.bus.write32(SEMAPHORE, 1).unwrap();
    assert_eq!(chip.read(SEMAPHORE), Ok(2));
}

#[test]
fn the_engine_runs_only_with_a_clock_and_without_a_reset() {
    let mut chip = Chip::new();
    assert_eq!(chip.pc_after_a_step(), RESET_VECTOR, "no clock");
    chip.bus.write32(CLOCK, CLOCK_ON).unwrap();
    assert_eq!(chip.pc_after_a_step(), VirtAddr(0xBFC0_0004));
    chip.bus.write32(CLOCK, 0).unwrap();
    assert_eq!(chip.pc_after_a_step(), VirtAddr(0xBFC0_0004), "stopped");
    chip.bus.write32(CLOCK, CLOCK_ON).unwrap();
    chip.engine.cpu.set_register(29, 1);
    chip.bus.write32(RESET, IN_RESET).unwrap();
    assert_eq!(chip.pc_after_a_step(), RESET_VECTOR, "in reset");
    assert_eq!(chip.engine.cpu.register(29), 0, "as after power-on");
    assert_eq!(chip.pc_after_a_step(), RESET_VECTOR, "in reset");
    chip.bus.write32(RESET, 0).unwrap();
    assert_eq!(chip.pc_after_a_step(), VirtAddr(0xBFC0_0004));
}

/// The option is of the run, and the warnings are for its end.
#[test]
fn a_reset_does_not_change_the_option_of_the_video_unit() {
    let mut chip = Chip::new();
    chip.engine.cpu.video_unit.keep_busy();
    assert_eq!(chip.engine.cpu.video_unit.read(0x200), Ok(0));
    chip.bus.write32(CLOCK, CLOCK_ON).unwrap();
    chip.bus.write32(RESET, IN_RESET).unwrap();
    chip.step();
    assert_eq!(chip.engine.warnings().len(), 1);
    assert_eq!(chip.engine.cpu.video_unit.read(0x200), Ok(0));
}

#[test]
fn an_interrupt_of_the_main_cpu_gets_to_the_private_controller() {
    let mut chip = Chip::new();
    chip.bus.write32(CLOCK, CLOCK_ON).unwrap();
    chip.step();
    assert_eq!(chip.read(FLAGS), Ok(0));
    chip.bus.write32(INTERRUPT, 1).unwrap();
    chip.step();
    assert_eq!(chip.read(FLAGS), Ok(1 << 31));
    chip.write(MASK, 1 << 31).unwrap();
    assert_eq!(chip.read(PhysAddr(0x1C30_0000)), Ok(1 << 31));
}

/// The start code writes these values. See docs/hardware/media-engine.md#registers
#[test]
fn the_vme_accepts_only_the_known_start_values() {
    let mut chip = Chip::new();
    let reset = PhysAddr(0x1CC0_0010);
    chip.write(reset, 1).unwrap();
    assert_eq!(chip.read(reset), Ok(0), "the reset is complete");
    for (offset, value) in [(0x70, 1), (0x30, 8), (0x40, 2)] {
        let at = PhysAddr(0x1CC0_0000 + offset);
        assert_eq!(chip.write(at, value), Ok(()), "{at}");
        let fault = Fault::Unsupported {
            device: "VME",
            what: "the start value",
            value: value + 1,
        };
        assert_eq!(chip.write(at, value + 1), Err(fault), "{at}");
    }
    let unknown = Fault::Register {
        device: "VME",
        offset: 0x20,
    };
    assert_eq!(chip.write(PhysAddr(0x1CC0_0020), 0), Err(unknown));
}

/// The main CPU does not use these registers. See docs/hardware/memory-protection.md
#[test]
fn the_engine_can_protect_the_memory_after_the_first_8_mib() {
    let mut chip = Chip::new();
    for at in [PhysAddr(0x1C00_0010), PhysAddr(0x1C00_002C)] {
        assert!(chip.bus.read32(at).is_err(), "{at}");
        chip.write(at, 0xFFFF_FFF3).unwrap();
        assert_eq!(chip.read(at), Ok(0xFFFF_FFF3), "{at}");
    }
}
