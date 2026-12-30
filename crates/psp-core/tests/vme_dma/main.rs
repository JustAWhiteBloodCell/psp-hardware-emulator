//! The memory of the VME and its DMA. See docs/hardware/media-engine.md#dma-of-the-vme

mod configuration;
mod filter;
mod guesses;
mod lines;
mod rotation;
mod run;
mod sources;
mod waves;

use psp_core::{
    access::Access, address::PhysAddr, bus::Bus, cpu::StopCause, fault::Fault,
    media_engine::MediaEngine, memory::Memory, saved_state::StateFile,
    system_registers::SystemRegisters, warning::Warning,
};
use std::{cell::RefCell, rc::Rc};

const DEVICE: &str = "VME DMA";
const CONTROL: u32 = 0x00;
const SETTING: u32 = 0x04;
const COMMAND: u32 = 0x08;
const LOCAL_ADDRESS: u32 = 0x10;
const UNITS: u32 = 0x14;
const VME_ADDRESS: u32 = 0x18;
const BUFFERS: u32 = 0x1C;
const VALUE: u32 = 0x2C;
const FILL: u32 = 0x20;
const CLEAR: u32 = 0x21;
const COPY_TO_VME: u32 = 0x40;
const COPY_FROM_VME: u32 = 0x48;
const FLAGS: PhysAddr = PhysAddr(0x1C30_0004);
const LINE: u32 = 1 << 5;
/// `beq zero, zero, -1`, so the CPU of the Media Engine stays there.
const WAIT: u32 = 0x1000_FFFF;

struct Chip {
    engine: MediaEngine,
    bus: Bus,
}

impl Chip {
    fn new() -> Self {
        let registers = Rc::new(RefCell::new(SystemRegisters::new(0x14)));
        let mut rom = [0; 0x1000];
        rom[..4].copy_from_slice(&WAIT.to_le_bytes());
        let mut bus = Bus::new(Memory::new(rom));
        bus.attach(PhysAddr(0x1C10_0000), 0x100, Box::new(registers.clone()));
        bus.write32(PhysAddr(0x1C10_0050), 1).unwrap();
        Self {
            engine: MediaEngine::new(registers),
            bus,
        }
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.store(0x040F_F000 + offset, value)
    }

    fn store(&mut self, at: u32, value: u32) -> Result<(), Fault> {
        self.engine.view(&mut self.bus).write32(PhysAddr(at), value)
    }

    fn read(&mut self, at: u32) -> u32 {
        self.engine
            .view(&mut self.bus)
            .read32(PhysAddr(at))
            .unwrap()
    }

    /// Writes the registers and does one step, in which the DMA works.
    fn run(&mut self, registers: &[(u32, u32)]) -> Result<(), Fault> {
        for &(offset, value) in registers {
            self.write(offset, value)?;
        }
        self.engine.step(&mut self.bus).map_err(|stop| {
            let StopCause::Fault(fault) = stop.cause else {
                panic!("{:?}", stop.cause);
            };
            fault
        })
    }

    /// The word of the VME with this DMA address.
    fn word(&mut self, address: u32) -> u32 {
        self.read(0x0400_0000 + 4 * address)
    }

    fn is_line_active(&mut self) -> bool {
        self.engine.step(&mut self.bus).unwrap();
        self.read(FLAGS.0) & LINE != 0
    }

    fn save(&mut self) -> Vec<u8> {
        let mut file = StateFile::save();
        self.bus.state(&mut file).unwrap();
        file.scope("Media Engine", |file| self.engine.saved_state(file))
            .unwrap();
        file.into_bytes().unwrap()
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
fn the_cpu_sees_the_words_of_the_buffers() {
    let mut chip = Chip::new();
    for (at, value) in [
        (0x0400_0000, 1),
        (0x0400_7FFC, 0x7F_FFFF),
        (0x0402_0000, 2),
        (0x0402_7FFC, 0xFFFF_FFFF),
    ] {
        chip.store(at, value).unwrap();
        assert_eq!(chip.read(at), value, "{at:#x}");
    }
    chip.store(0x0400_0000, 0x1280_0000).unwrap();
    assert_eq!(chip.read(0x0400_0000), 0xFF80_0000, "24 bits with a sign");
    for offset in [0x8000, 0x1_FFFC] {
        let fault = Fault::Register {
            device: "VME memory",
            offset,
        };
        assert_eq!(chip.store(0x0400_0000 + offset, 0), Err(fault));
    }
}

#[test]
fn a_fill_changes_only_its_words() {
    let mut chip = Chip::new();
    for (address, value) in [(0x7FF, 5), (0x800, 6), (0x801, 7), (0x802, 8)] {
        chip.store(0x0400_0000 + 4 * address, value).unwrap();
    }
    chip.run(&[(UNITS, 1), (VME_ADDRESS, 0x800), (COMMAND, CLEAR)])
        .unwrap();
    assert_eq!(
        [0x7FF, 0x800, 0x801, 0x802].map(|at| chip.word(at)),
        [5, 0, 0, 8]
    );
    chip.run(&[
        (UNITS, 0),
        (VME_ADDRESS, 0x801),
        (VALUE, 0x4000),
        (COMMAND, FILL),
    ])
    .unwrap();
    assert_eq!(
        [0x7FF, 0x800, 0x801, 0x802].map(|at| chip.word(at)),
        [5, 0, 0x4000, 8]
    );
    assert_eq!(chip.engine.warnings(), []);
}

/// Bits 1 to 3 select three more buffers of the first group, and bits 5 to 7 of the second one.
#[test]
fn a_fill_can_use_more_buffers() {
    let mut chip = Chip::new();
    for (buffers, start) in [(0x0E, 0x10), (0x60, 0x8010)] {
        chip.run(&[
            (BUFFERS, buffers),
            (UNITS, 0xF),
            (VME_ADDRESS, start),
            (VALUE, 9),
            (COMMAND, FILL),
        ])
        .unwrap();
        chip.run(&[(BUFFERS, 0)]).unwrap();
        for buffer in 0..4 {
            let is_used = buffer == 0 || buffers & (1 << buffer | 0x10 << buffer) != 0;
            let address = start + 0x800 * buffer;
            let words = [address - 1, address, address + 0xF, address + 0x10];
            let expected = if is_used { [0, 9, 9, 0] } else { [0; 4] };
            assert_eq!(words.map(|at| chip.word(at)), expected, "{address:#x}");
        }
    }
}

#[test]
fn a_copy_reads_the_two_memories() {
    let mut chip = Chip::new();
    for (at, address) in [(0x0000_1000, 0x9C00), (0x0800_2000, 0x83F8)] {
        chip.store(at, 0x0012_3456).unwrap();
        chip.store(at + 4, 0xFFFF_FFFE).unwrap();
        chip.store(at + 8, 7).unwrap();
        chip.run(&[
            (LOCAL_ADDRESS, 0x4000_0000 | at),
            (UNITS, 1),
            (VME_ADDRESS, address),
            (COMMAND, COPY_TO_VME),
        ])
        .unwrap();
        let words = [address, address + 1, address + 2];
        assert_eq!(words.map(|at| chip.word(at)), [0x0012_3456, 0xFFFF_FFFE, 0]);
    }
}

#[test]
fn a_copy_changes_only_its_block_of_the_ram() {
    let mut chip = Chip::new();
    for (word, value) in [(0x9C00, 0x0012_3456), (0x9C01, 0xFFFF_FFFE), (0x9C02, 7)] {
        chip.store(0x0400_0000 + 4 * word, value).unwrap();
    }
    for at in [0x0000_1000, 0x0800_2000] {
        chip.store(at + 8, 9).unwrap();
        chip.run(&[
            (LOCAL_ADDRESS, 0x4000_0000 | at),
            (UNITS, 1),
            (VME_ADDRESS, 0x9C00),
            (COMMAND, COPY_FROM_VME),
        ])
        .unwrap();
        let words = [at, at + 4, at + 8].map(|at| chip.read(at));
        assert_eq!(words, [0x0012_3456, 0xFFFF_FFFE, 9]);
    }
}

/// The program starts the next command only after the end, but the state can be between them.
#[test]
fn the_end_comes_with_the_command() {
    let mut chip = Chip::new();
    assert!(!chip.is_line_active());
    chip.run(&[
        (CONTROL, 0x9B),
        (UNITS, 0),
        (VME_ADDRESS, 0),
        (COMMAND, CLEAR),
    ])
    .unwrap();
    assert!(chip.is_line_active());
    assert_eq!(chip.read(0x040F_F000), 0x9B, "no busy bit");
}

#[test]
fn a_saved_state_has_the_words_and_the_command() {
    let mut chip = Chip::new();
    chip.store(0x0402_0004, 0xFFFF_FFFB).unwrap();
    for (offset, value) in [
        (UNITS, 0),
        (VME_ADDRESS, 0x8002),
        (VALUE, 3),
        (COMMAND, FILL),
    ] {
        chip.write(offset, value).unwrap();
    }
    let bytes = chip.save();
    let mut loaded = Chip::new();
    let mut file = StateFile::load(&bytes).unwrap();
    loaded.bus.state(&mut file).unwrap();
    file.scope("Media Engine", |file| loaded.engine.saved_state(file))
        .unwrap();
    for chip in [&mut chip, &mut loaded] {
        chip.engine.step(&mut chip.bus).unwrap();
        assert_eq!([0x8001, 0x8002].map(|at| chip.word(at)), [0xFFFF_FFFB, 3]);
    }
    assert!(chip.save() == loaded.save());
}

/// The program of 6.61 writes the bit of the transfer after its end.
#[test]
fn the_control_register_accepts_the_end_of_a_transfer() {
    let mut chip = Chip::new();
    chip.run(&[(UNITS, 0), (VME_ADDRESS, 0), (COMMAND, CLEAR)])
        .unwrap();
    for value in [0x82, 0x88, 0x90] {
        assert_eq!(chip.write(CONTROL, value), Ok(()), "{value:#x}");
        assert_eq!(chip.read(0x040F_F000), value, "no busy bit");
        assert!(chip.is_line_active());
    }
    for value in [0x02, 0x80, 0x81, 0x8A, 0x182] {
        let expected = unsupported("the control value", value);
        assert_eq!(chip.write(CONTROL, value), expected);
    }
}

/// The program selects one of them from the clocks.
#[test]
fn the_setting_has_two_known_values() {
    let mut chip = Chip::new();
    chip.write(SETTING, 0x0001_031B).unwrap();
    chip.write(SETTING, 0x0000_031B).unwrap();
    assert!(chip.write(SETTING, 0x0000_031A).is_err());
    assert!(chip.write(SETTING, 0x0002_031B).is_err());
}

/// The program loads and runs a configuration at its start, before it uses the result.
#[test]
fn the_first_configuration_gives_a_warning() {
    let mut chip = Chip::new();
    chip.write(SETTING, 0x0001_031B).unwrap();
    chip.run(&[(LOCAL_ADDRESS, 0x4017_7430), (COMMAND, 0x1D)])
        .unwrap();
    let expected = Warning {
        device: DEVICE,
        what: "did not run the configuration of command".into(),
        value: 0x1D,
        count: 1,
    };
    assert_eq!(chip.engine.warnings(), [expected]);
    assert!(chip.is_line_active());
}

#[test]
fn a_value_that_we_do_not_know_is_a_fault() {
    let mut chip = Chip::new();
    for (offset, what, value) in [
        (CONTROL, "the control value", 0x9A),
        (SETTING, "the setting", 0x0001_031A),
        (COMMAND, "the command", 0x4C),
        (LOCAL_ADDRESS, "the local address", 0x0017_7430),
        (LOCAL_ADDRESS, "the local address", 0x4017_7431),
        (VME_ADDRESS, "the VME address", 0x1_0000),
        (BUFFERS, "the buffers", 0x01),
        (BUFFERS, "the buffers", 0x100),
        (VALUE, "the fill value", 0x0100_0000),
    ] {
        assert_eq!(chip.write(offset, value), unsupported(what, value));
    }
    let unknown = Fault::Register {
        device: DEVICE,
        offset: 0x30,
    };
    assert_eq!(chip.write(0x30, 0), Err(unknown));
}

#[test]
fn a_transfer_that_we_do_not_know_is_a_fault() {
    let absent = |address| unsupported("a word at the VME address", address);
    let outside = |buffers| unsupported("a fill of this block with the buffers", buffers);
    let copy = [(LOCAL_ADDRESS, 0x4000_0000), (UNITS, 1), (VME_ADDRESS, 0)];
    let fill =
        |buffers, units, address| [(BUFFERS, buffers), (UNITS, units), (VME_ADDRESS, address)];
    for (registers, command, expected) in [
        (fill(0, 1, 0x1FFF), CLEAR, absent(0x2000)),
        (fill(0, 0, 0x7FFF), CLEAR, absent(0x7FFF)),
        (fill(0, 1, 0x9FFF), CLEAR, absent(0xA000)),
        (fill(0x0E, 0, 0x800), CLEAR, outside(0x0E)),
        (fill(0x0E, 1, 0x7FF), CLEAR, outside(0x0E)),
        (fill(0x0E, 0, 0x8000), CLEAR, outside(0x0E)),
        (fill(0xE0, 0, 0), CLEAR, outside(0xE0)),
    ] {
        let mut chip = Chip::new();
        chip.run(&registers).unwrap();
        assert_eq!(chip.run(&[(COMMAND, command)]), expected);
    }
    let mut chip = Chip::new();
    chip.run(&copy).unwrap();
    let fault = unsupported("a copy with the buffers", 0x0E);
    assert_eq!(chip.run(&[(BUFFERS, 0x0E), (COMMAND, COPY_TO_VME)]), fault);
    let mut chip = Chip::new();
    let graphics_memory = [(LOCAL_ADDRESS, 0x4400_0000), (UNITS, 0), (VME_ADDRESS, 0)];
    chip.run(&graphics_memory).unwrap();
    let fault = Err(Fault::Unmapped(PhysAddr(0x0400_0000)));
    assert_eq!(chip.run(&[(COMMAND, COPY_TO_VME)]), fault);
}

#[test]
fn a_command_without_its_parameters_is_a_fault() {
    for command in [0x04, 0x1D, FILL, CLEAR, COPY_TO_VME, COPY_FROM_VME] {
        let mut chip = Chip::new();
        let fault = unsupported("the command without its parameters", command);
        assert_eq!(chip.write(COMMAND, command), fault);
        assert!(!chip.is_line_active());
    }
}

/// We did not do this run, so no word can go into a result before the program writes it.
#[test]
fn a_word_after_the_first_configuration_is_unknown() {
    let mut chip = Chip::new();
    chip.store(0x0400_0004, 5).unwrap();
    let start = [(LOCAL_ADDRESS, 0x4017_7430), (COMMAND, 0x1D)];
    chip.run(&start).unwrap();
    let unknown = |address| {
        Err(Fault::Unsupported {
            device: "VME memory",
            what: "a word that an unknown run possibly changed",
            value: address,
        })
    };
    let at = PhysAddr(0x0402_0004);
    let read = chip.engine.view(&mut chip.bus).read32(at).map(|_| ());
    assert_eq!(read, unknown(0x8001));
    chip.run(&[(UNITS, 0), (VME_ADDRESS, 0x8001), (COMMAND, CLEAR)])
        .unwrap();
    assert_eq!([0x8001].map(|at| chip.word(at)), [0]);

    let bytes = chip.save();
    let mut chip = Chip::new();
    let mut file = StateFile::load(&bytes).unwrap();
    chip.bus.state(&mut file).unwrap();
    file.scope("Media Engine", |file| chip.engine.saved_state(file))
        .unwrap();
    let copy = [
        (VME_ADDRESS, 1),
        (0x20, 0),
        (0x24, 0),
        (0x28, 0),
        (COMMAND, 0x58),
    ];
    assert_eq!(chip.run(&copy), unknown(1));
}
