//! The values are from the start of the 1.50 program for the Media Engine.
//! See docs/hardware/media-engine.md#dma-of-the-vme

use psp_core::{
    access::Access, address::PhysAddr, bus::Bus, fault::Fault, media_engine::MediaEngine,
    memory::Memory, system_registers::SystemRegisters, warning::Warning,
};
use std::{cell::RefCell, rc::Rc};

const DEVICE: &str = "VME DMA";
const CONTROL: u32 = 0x00;
const SETTING: u32 = 0x04;
const COMMAND: u32 = 0x08;
const LOCAL_ADDRESS: u32 = 0x10;
const UNITS: u32 = 0x14;
const VME_ADDRESS: u32 = 0x18;
const FLAGS: PhysAddr = PhysAddr(0x1C30_0004);
const LINE: u32 = 1 << 5;

struct Chip {
    engine: MediaEngine,
    bus: Bus,
}

impl Chip {
    fn new() -> Self {
        let registers = Rc::new(RefCell::new(SystemRegisters::new(0x14)));
        let mut bus = Bus::new(Memory::new([0; 0x1000]));
        bus.attach(PhysAddr(0x1C10_0000), 0x100, Box::new(registers.clone()));
        bus.write32(PhysAddr(0x1C10_0050), 1).unwrap();
        Self {
            engine: MediaEngine::new(registers),
            bus,
        }
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        let at = PhysAddr(0x040F_F000 + offset);
        self.engine.view(&mut self.bus).write32(at, value)
    }

    fn read(&mut self, at: PhysAddr) -> u32 {
        self.engine.view(&mut self.bus).read32(at).unwrap()
    }

    fn is_line_active(&mut self) -> bool {
        self.engine.step(&mut self.bus).unwrap();
        self.read(FLAGS) & LINE != 0
    }
}

fn unsupported(what: &'static str, value: u32) -> Result<(), Fault> {
    Err(Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    })
}

#[test]
fn each_transfer_of_the_start_ends_immediately_with_a_warning() {
    let mut chip = Chip::new();
    chip.write(CONTROL, 0x9B).unwrap();
    chip.write(SETTING, 0x0001_031B).unwrap();
    assert!(!chip.is_line_active());

    chip.write(LOCAL_ADDRESS, 0x4017_7430).unwrap();
    chip.write(COMMAND, 0x1D).unwrap();
    assert!(chip.is_line_active());
    assert_eq!(chip.read(PhysAddr(0x040F_F000)), 0x9B);
    let warning = Warning::VmeTransfer { command: 0x1D };
    assert_eq!(chip.engine.take_warnings(), [warning]);

    for address in [0, 0x800, 0x1000, 0x1800, 0x8000, 0x8800, 0x9000, 0x9800] {
        chip.write(UNITS, 0x7FF).unwrap();
        chip.write(VME_ADDRESS, address).unwrap();
        chip.write(COMMAND, 0x21).unwrap();
        let warning = Warning::VmeTransfer { command: 0x21 };
        assert_eq!(chip.engine.take_warnings(), [warning], "{address:#x}");
    }
    assert!(chip.engine.take_warnings().is_empty());
}

#[test]
fn a_value_that_the_start_does_not_use_is_a_fault() {
    let mut chip = Chip::new();
    for (offset, what, value) in [
        (CONTROL, "the control value", 0x9A),
        (SETTING, "the setting", 0x0001_031A),
        (COMMAND, "the command", 0x40),
        (LOCAL_ADDRESS, "the local address", 0x4020_0000),
        (LOCAL_ADDRESS, "the local address", 0x0017_7430),
        (LOCAL_ADDRESS, "the local address", 0x4017_7431),
        (UNITS, "the number of units", 0x7FE),
        (VME_ADDRESS, "the VME address", 0x2000),
        (VME_ADDRESS, "the VME address", 0xA000),
    ] {
        assert_eq!(chip.write(offset, value), unsupported(what, value));
    }
    let unknown = Fault::Register {
        device: DEVICE,
        offset: 0x1C,
    };
    assert_eq!(chip.write(0x1C, 0), Err(unknown));
    assert!(chip.engine.take_warnings().is_empty());
}

#[test]
fn a_command_without_its_parameters_is_a_fault() {
    let mut chip = Chip::new();
    for command in [0x1D, 0x21] {
        let fault = unsupported("the command", command);
        assert_eq!(chip.write(COMMAND, command), fault);
    }
    assert!(!chip.is_line_active());
}

#[test]
fn a_warning_is_readable() {
    let warning = Warning::VmeTransfer { command: 0x1D };
    let expected = "the DMA of the VME copied nothing for command 0x1d";
    assert_eq!(warning.to_string(), expected);
}
