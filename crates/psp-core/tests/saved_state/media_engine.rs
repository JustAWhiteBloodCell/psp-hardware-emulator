//! The private devices of the Media Engine, through the bus of its CPU.

use psp_core::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    crypto::sha1::sha1,
    media_engine::MediaEngine,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    system_registers::SystemRegisters,
};
use std::{cell::RefCell, rc::Rc};

const VME_DMA: u32 = 0x040F_F000;
const FLAGS: PhysAddr = PhysAddr(0x1C30_0004);

/// These addresses keep their values.
const REGISTERS: [(u32, u32); 7] = [
    (0x0000_0000, 1),
    (0x001F_FFFC, 2),
    (0x1C00_0010, 3),
    (0x1C10_0050, 4),
    (0x1C20_0000, 5),
    (0x1C30_0008, 6),
    (VME_DMA, 0x9B),
];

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

    fn write(&mut self, at: u32, value: u32) {
        let mut view = self.engine.view(&mut self.bus);
        view.write32(PhysAddr(at), value).unwrap();
    }

    fn read(&mut self, at: PhysAddr) -> u32 {
        self.engine.view(&mut self.bus).read32(at).unwrap()
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        // This test does not examine the system registers, which the main bus has.
        let owner = SectionId {
            name: "system registers",
            version: 1,
        };
        file.section(owner, |_| Ok(()))?;
        self.engine.saved_state(file)
    }

    fn reload(&mut self) -> Self {
        let mut file = StateFile::save();
        self.state(&mut file).unwrap();
        let bytes = file.into_bytes().unwrap();
        let mut chip = Self::new();
        let mut file = StateFile::load(&bytes).unwrap();
        chip.state(&mut file).unwrap();
        file.end().unwrap();
        chip
    }
}

#[test]
fn the_private_devices_keep_their_values() {
    let mut chip = Chip::new();
    for (at, value) in REGISTERS {
        chip.write(at, value);
    }
    let mut loaded = chip.reload();
    for (at, value) in REGISTERS {
        assert_eq!(loaded.read(PhysAddr(at)), value, "{at:#x}");
    }
}

/// A program can save the state between all steps of a transfer.
#[test]
fn the_dma_of_the_vme_continues_after_each_step() {
    let mut chip = Chip::new();
    for (offset, value) in [
        (0x10, 0x4000_0000),
        (0x08, 0x1D),
        (0x18, 0),
        (0x14, 0x7FF),
        (0x08, 0x21),
    ] {
        chip = chip.reload();
        chip.write(VME_DMA + offset, value);
        chip = chip.reload();
        chip.engine.step(&mut chip.bus).unwrap();
    }
    let mut loaded = chip.reload();
    assert_eq!(loaded.engine.warnings(), chip.engine.warnings());
    assert_eq!(chip.engine.warnings().len(), 1);
    loaded.engine.step(&mut loaded.bus).unwrap();
    assert_ne!(loaded.read(FLAGS) & 1 << 5, 0, "no interrupt");
}

#[test]
fn the_warnings_of_the_video_unit_stay() {
    let mut chip = Chip::new();
    chip.engine.cpu.video_unit.keep_busy();
    chip.engine
        .cpu
        .video_unit
        .write(0x112, 5, &mut chip.bus)
        .unwrap();
    assert_eq!(chip.engine.warnings().len(), 1);
    assert_eq!(chip.reload().engine.warnings(), chip.engine.warnings());
}

impl Chip {
    fn write_video(&mut self, number: u32, value: u32) {
        let unit = &mut self.engine.cpu.video_unit;
        unit.write(number, value, &mut self.bus).unwrap();
    }

    fn read_video(&mut self, number: u32) -> u32 {
        self.engine.cpu.video_unit.read(number).unwrap()
    }
}

/// A program can save the state between all accesses to the video unit.
#[test]
fn the_video_unit_continues_after_each_write() {
    let mut chip = Chip::new();
    let stream = [0u8, 0, 1, 0x67, 0x12, 0x34, 0, 0, 3, 1, 0x5A];
    for (at, byte) in (0x0800_0100..).zip(stream) {
        chip.bus.write8(PhysAddr(at), byte).unwrap();
    }
    // The register has bit 18 for the main RAM, and the number of the block.
    for (number, value) in [
        (0x112, 0),
        (0x111, 0x20_0000),
        (0x200, 1 << 18 | 0x10),
        (0x201, 8),
        (0x202, 1),
        (0x203, 0),
        (0x350, 0),
        (0x350, 1),
    ] {
        chip.write_video(number, value);
        // The main RAM is not a part of this state.
        chip.engine = chip.reload().engine;
    }
    assert_eq!(chip.read_video(0x371), 0x67);
    for (count, bits) in [(4, 1), (12, 0x234), (16, 0), (4, 0), (12, 0x15A), (1, 0)] {
        chip.write_video(0x360, count);
        chip.engine = chip.reload().engine;
        assert_eq!(chip.read_video(0x362), bits, "{count} bits");
    }
    assert_eq!(chip.read_video(0x363), 0, "the memory after the data is 0");
}

#[test]
fn the_cpu_continues() {
    let mut chip = Chip::new();
    for _ in 0..5 {
        chip.engine.step(&mut chip.bus).unwrap();
    }
    let loaded = chip.reload();
    assert_eq!(loaded.engine.cpu.pc(), chip.engine.cpu.pc());
}

/// The hash is correct here, but a program cannot write these values.
#[test]
fn a_register_of_the_dma_with_a_damaged_value_is_an_error() {
    let mut chip = Chip::new();
    let registers = [
        (0x10, 0x4012_3454),
        (0x18, 0x1234),
        (0x1C, 0x00CC),
        (0x20, 0x2344),
        (0x24, 0x3454),
        (0x2C, 0x0045_6789),
    ];
    for (offset, value) in registers {
        chip.write(VME_DMA + offset, value);
    }
    let mut file = StateFile::save();
    chip.state(&mut file).unwrap();
    let good = file.into_bytes().unwrap();
    for (offset, value) in registers {
        let result = Chip::new().load(&damage(&good, value));
        let expected = Err(StateError::Invalid {
            section: "VME DMA".into(),
            what: "a register of the DMA",
        });
        assert_eq!(result, expected, "{offset:#x}");
    }
}

/// Changes this value in the section of the DMA to one with all bits.
fn damage(good: &[u8], value: u32) -> Vec<u8> {
    let find = |bytes: &[u8], start: usize| {
        let mut windows = good[start..].windows(bytes.len());
        start + windows.position(|window| window == bytes).unwrap()
    };
    let at = find(&value.to_le_bytes(), find(b"VME DMA", 0));
    let mut bytes = good[..good.len() - 20].to_vec();
    bytes[at..at + 4].fill(0xFF);
    bytes.extend(sha1(&bytes));
    bytes
}

impl Chip {
    fn load(&mut self, bytes: &[u8]) -> Result<(), StateError> {
        self.state(&mut StateFile::load(bytes)?)
    }
}
