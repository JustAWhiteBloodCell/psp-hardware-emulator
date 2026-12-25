//! The unit for variable lengths, with an invented table.
//! See docs/hardware/media-engine.md#unit-for-variable-lengths

use psp_core::{
    access::Access, address::PhysAddr, bus::Bus, cpu::StopCause, fault::Fault,
    media_engine::MediaEngine, memory::Memory, saved_state::StateFile,
    system_registers::SystemRegisters,
};
use std::{cell::RefCell, rc::Rc};

const DEVICE: &str = "unit for variable lengths";
const UNIT: u32 = 0x0410_0000;
const CONTROL: u32 = 0x00;
const POSITION: u32 = 0x20;
const WITH_SIGN: u32 = 0x0001_05C1;
const WITH_SIGN_BITS: u32 = 0x0001_06C1;
const ERROR: u32 = 2;
const DATA: u32 = 0x0800_1000;
const SYMBOLS: u32 = 0x3001;
const LENGTHS: u32 = 0x3011;
/// `beq zero, zero, -1`, so the CPU of the Media Engine stays there.
const WAIT: u32 = 0x1000_FFFF;

struct Chip {
    engine: MediaEngine,
    bus: Bus,
}

/// The parameters that change between the tests.
struct Codes {
    control: u32,
    count: u32,
    group: u32,
    in_symbol: u32,
    bits: u32,
    position: u32,
}

const ONE: Codes = Codes {
    control: WITH_SIGN,
    count: 4,
    group: 1,
    in_symbol: 1,
    bits: 3,
    position: 0,
};

impl Chip {
    /// The codes are 0, 10, 110 and 111, and they give these symbols.
    fn new(symbols: [u8; 4], data: &str) -> Self {
        let registers = Rc::new(RefCell::new(SystemRegisters::new(0x14)));
        let mut rom = [0; 0x1000];
        rom[..4].copy_from_slice(&WAIT.to_le_bytes());
        let mut bus = Bus::new(Memory::new(rom));
        bus.attach(PhysAddr(0x1C10_0000), 0x100, Box::new(registers.clone()));
        bus.write32(PhysAddr(0x1C10_0050), 1).unwrap();
        let mut chip = Self {
            engine: MediaEngine::new(registers),
            bus,
        };
        let [a, b, c, d] = symbols;
        for (at, symbol) in (SYMBOLS..).zip([a, a, a, a, b, b, c, d]) {
            chip.store8(at, symbol);
        }
        for (symbol, length) in symbols.into_iter().zip([1, 2, 3, 3]) {
            chip.store8(LENGTHS + u32::from(symbol), length);
        }
        let bits: Vec<u8> = data.bytes().filter(|bit| *bit != b' ').collect();
        for (at, bits) in (DATA..).zip(bits.chunks(8)) {
            let byte = (0..8).fold(0, |byte, index| {
                byte << 1 | u8::from(bits.get(index) == Some(&b'1'))
            });
            chip.store8(at, byte);
        }
        chip
    }

    fn store8(&mut self, at: u32, value: u8) {
        let mut view = self.engine.view(&mut self.bus);
        view.write8(PhysAddr(at), value).unwrap();
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        let at = PhysAddr(UNIT + offset);
        self.engine.view(&mut self.bus).write32(at, value)
    }

    fn read(&mut self, offset: u32) -> u32 {
        let at = PhysAddr(UNIT + offset);
        self.engine.view(&mut self.bus).read32(at).unwrap()
    }

    /// Writes all registers in the sequence of the program.
    fn start(&mut self, codes: &Codes, result: u32) -> Result<(), Fault> {
        for (offset, value) in [
            (0x04, codes.count),
            (0x08, codes.group),
            (0x0C, codes.in_symbol),
            (0x10, codes.bits),
            (0x14, 3),
            (0x18, 0),
            (0x1C, 0x4000_0000 | DATA),
            (0x20, codes.position),
            (0x24, 0x4000_0000 | SYMBOLS),
            (0x28, 0x4000_0000 | LENGTHS),
            (0x2C, 0),
            (0x30, result),
            (0x3C, 0x2000),
            (CONTROL, codes.control),
        ] {
            self.write(offset, value)?;
        }
        Ok(())
    }

    /// In this step, the unit works.
    fn step(&mut self) -> Result<(), Fault> {
        self.engine.step(&mut self.bus).map_err(|stop| {
            let StopCause::Fault(fault) = stop.cause else {
                panic!("{:?}", stop.cause);
            };
            fault
        })
    }

    fn run(&mut self, codes: &Codes) -> Vec<i32> {
        self.start(codes, 0x4400_0000).unwrap();
        self.step().unwrap();
        assert_eq!(self.read(CONTROL), 0);
        (0..=codes.count).map(|index| self.value(index)).collect()
    }

    /// Value N is in buffer N % 4.
    fn value(&mut self, index: u32) -> i32 {
        let at = PhysAddr(0x0400_0000 + 0x2000 * (index % 4) + 4 * (index / 4));
        let word = self.engine.view(&mut self.bus).read32(at).unwrap();
        word.cast_signed()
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
fn a_symbol_can_have_a_sign() {
    let mut chip = Chip::new([0, 3, 7, 4], "0 10 110 111 0 10");
    let codes = Codes { count: 6, ..ONE };
    assert_eq!(chip.run(&codes), [0, 3, -1, -4, 0, 3, 0]);
    assert_eq!(chip.read(POSITION), 12);
}

/// The sign bits come after the symbol, and only for values that are not 0.
#[test]
fn a_sign_can_be_a_bit_after_the_symbol() {
    let mut chip = Chip::new([0, 0b0001, 0b1000, 0b1011], "0 10 1 110 0 111 01");
    let codes = Codes {
        control: WITH_SIGN_BITS,
        count: 8,
        in_symbol: 2,
        bits: 2,
        ..ONE
    };
    assert_eq!(chip.run(&codes), [0, 0, -1, 0, 0, 2, 3, -2, 0]);
    assert_eq!(chip.read(POSITION), 13);
}

#[test]
fn a_group_starts_with_a_bit_that_tells_if_it_has_codes() {
    let mut chip = Chip::new([1, 2, 3, 0], "0 1 0 10 0 1 110 111");
    let codes = Codes {
        count: 8,
        group: 2,
        ..ONE
    };
    chip.write_ones(8);
    assert_eq!(chip.run(&codes), [0, 0, 1, 2, 0, 0, 3, 0, 1]);
    assert_eq!(chip.read(POSITION), 13);
}

impl Chip {
    fn write_ones(&mut self, last: u32) {
        for index in 0..=last {
            let at = PhysAddr(0x0400_0000 + 0x2000 * (index % 4) + 4 * (index / 4));
            self.engine.view(&mut self.bus).write32(at, 1).unwrap();
        }
    }
}

#[test]
fn the_data_can_start_and_the_result_can_continue_at_a_position() {
    let mut chip = Chip::new([1, 2, 3, 0], "1111 1111 111 10 0 110 10");
    let codes = Codes {
        position: 11,
        ..ONE
    };
    chip.start(&codes, 0x4400_2040).unwrap();
    chip.step().unwrap();
    let first = 0x2040 / 4;
    let values: Vec<i32> = (first..first + 4).map(|index| chip.value(index)).collect();
    assert_eq!(values, [2, 1, 3, 2]);
    assert_eq!(chip.read(POSITION), 19);
}

/// No table of the program has such a code.
#[test]
fn a_symbol_without_a_length_is_an_error() {
    let mut chip = Chip::new([1, 2, 3, 0], "0 10");
    chip.store8(LENGTHS + 2, 0);
    chip.start(&ONE, 0x4400_0000).unwrap();
    chip.step().unwrap();
    assert_eq!(chip.read(CONTROL), ERROR);
    assert_eq!(chip.read(POSITION), 0);
    assert_eq!(chip.engine.warnings().len(), 1);
    chip.write(CONTROL, 0).unwrap();
    assert_eq!(chip.read(CONTROL), 0);
}

#[test]
fn the_unit_can_continue_from_a_saved_state() {
    let mut chip = Chip::new([1, 2, 3, 0], "0 10 110 111");
    chip.start(&ONE, 0x4400_0000).unwrap();
    let mut file = StateFile::save();
    chip.state(&mut file);
    let bytes = file.into_bytes().unwrap();
    let mut loaded = Chip::new([0; 4], "");
    loaded.state(&mut StateFile::load(&bytes).unwrap());
    loaded.step().unwrap();
    assert_eq!([0, 1, 2, 3].map(|index| loaded.value(index)), [1, 2, 3, 0]);
    assert_eq!(loaded.read(POSITION), 9);
}

impl Chip {
    fn state(&mut self, file: &mut StateFile<'_>) {
        self.bus.state(file).unwrap();
        file.scope("Media Engine", |file| self.engine.saved_state(file))
            .unwrap();
    }
}

#[test]
fn a_value_that_the_program_does_not_use_is_a_fault() {
    let mut chip = Chip::new([0; 4], "");
    let start = chip.write(CONTROL, WITH_SIGN);
    assert_eq!(start, unsupported("a start without the register", 0x04));
    for (offset, what, value) in [
        (CONTROL, "the control value", 0x0001_07C1),
        (0x04, "the number of values", 0),
        (0x04, "the number of values", 0x2001),
        (0x08, "the size of a group", 3),
        (0x0C, "the number of values in a symbol", 3),
        (0x10, "the bits of a value", 9),
        (0x14, "the longest code", 17),
        (0x18, "the value of offset 0x18", 1),
        (0x1C, "the address", 0x0000_1000),
        (0x24, "the address", 0xC000_1000),
        (0x2C, "the value of offset 0x2C", 1),
        (0x30, "the address of the result", 0x4400_0004),
        (0x30, "the address of the result", 0x4402_0000),
        (0x3C, "the step between two buffers", 0x1000),
    ] {
        assert_eq!(chip.write(offset, value), unsupported(what, value));
    }
    for offset in [0x34, 0x38] {
        let device = DEVICE;
        let unknown = Err(Fault::Register { device, offset });
        assert_eq!(chip.write(offset, 0), unknown);
    }
}

#[test]
fn a_form_that_is_not_complete_is_a_fault() {
    let mut chip = Chip::new([0; 4], "");
    let part = Codes {
        count: 6,
        group: 4,
        ..ONE
    };
    let fault = unsupported("a part of a group in the number of values", 6);
    assert_eq!(chip.start(&part, 0x4400_0000), fault);
    let wide = Codes {
        in_symbol: 4,
        ..ONE
    };
    let fault = unsupported("a symbol with this number of bits", 12);
    assert_eq!(chip.start(&wide, 0x4400_0000), fault);
    chip.start(&ONE, 0x4400_7FF0).unwrap();
    chip.step().unwrap();
    let long = Codes { count: 5, ..ONE };
    let result = chip.start(&long, 0x4400_7FF0).and_then(|()| chip.step());
    assert_eq!(
        result,
        unsupported("a result after the last buffer", 0x2000)
    );
}
