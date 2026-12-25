use psp_core::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    buttons::{Button, Buttons, Stick},
    gpio::Gpio,
    memory::Memory,
    saved_state::StateFile,
    syscon::{self, Port, Syscon},
};
use std::{cell::RefCell, rc::Rc};

const PORT: u32 = 0x1E58_0000;
const DATA: u32 = PORT + 0x08;
const PINS: u32 = 0x1E24_0000;
const REQUEST: u32 = 1 << 3;
const HALF_SECOND: u32 = 111_000_000;

const GET_BUTTONS_AND_STICK: u8 = 0x08;
const GET_CLOCK: u8 = 0x09;
const GET_ALARM: u8 = 0x0A;
const SET_CLOCK: u8 = 0x20;
const SET_ALARM: u8 = 0x22;
const WRITE_SCRATCHPAD: u8 = 0x23;
const READ_SCRATCHPAD: u8 = 0x24;
const SET_PARAMETER: u8 = 0x25;
const GET_PARAMETER: u8 = 0x26;
const SET_UMD_POWER: u8 = 0x4B;

struct Board {
    bus: Bus,
    port: Rc<RefCell<Port>>,
}

impl Board {
    fn new() -> Self {
        let mut bus = Bus::new(Memory::local_ram());
        let chip = Syscon {
            version: 1,
            build_time: *b"200102030405",
            pommel_version: 0x9ABC_DEF0,
            scratchpad: [0; 32],
            parameter: [0; 8],
        };
        let port = syscon::attach(chip, Rc::new(RefCell::new(Gpio::new(0))), &mut bus);
        Self { bus, port }
    }

    fn started() -> Self {
        let mut board = Self::new();
        for (at, value) in [
            (PORT, 0xCF),
            (PORT + 4, 6),
            (PINS, REQUEST),
            (PINS + 0x40, u32::MAX),
        ] {
            board.write(at, value);
        }
        board
    }

    fn write(&mut self, at: u32, value: u32) {
        self.bus.write32(PhysAddr(at), value).unwrap();
    }

    fn read(&mut self, at: u32) -> u32 {
        self.bus.read32(PhysAddr(at)).unwrap()
    }

    fn put(&mut self, command: u8, data: &[u8]) {
        let mut bytes = vec![command, data.len() as u8 + 2];
        bytes.extend(data);
        let sum = bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
        bytes.push(!sum);
        bytes.resize(bytes.len().next_multiple_of(2), 0xFF);
        for pair in bytes.as_chunks().0 {
            self.write(DATA, u16::from_be_bytes(*pair).into());
        }
    }

    fn request(&mut self) {
        self.write(PINS + 0x08, REQUEST);
        self.write(PINS + 0x0C, REQUEST);
    }

    /// All words of the answer, and the pins and the status after them.
    fn answer(&mut self) -> Vec<u32> {
        let mut words = vec![self.read(PINS + 4), self.read(PORT + 0x18)];
        while self.read(PORT + 0x0C) & 4 != 0 {
            words.push(self.read(DATA));
        }
        words
    }

    fn ask(&mut self, command: u8, data: &[u8]) -> Vec<u32> {
        self.put(command, data);
        self.request();
        self.answer()
    }

    fn reload(&mut self) -> Self {
        let mut file = StateFile::save();
        self.bus.state(&mut file).unwrap();
        let bytes = file.into_bytes().unwrap();
        let mut board = Self::new();
        let mut file = StateFile::load(&bytes).unwrap();
        board.bus.state(&mut file).unwrap();
        file.end().unwrap();
        board
    }
}

/// The CPU put the command into the queue, but it did not ask syscon yet.
#[test]
fn a_command_continues_before_the_request() {
    let mut board = Board::started();
    board.put(GET_CLOCK, &[]);
    let mut loaded = board.reload();
    for board in [&mut board, &mut loaded] {
        board.request();
    }
    let answer = board.answer();
    assert!(answer.len() > 2, "no answer");
    assert_eq!(loaded.answer(), answer);
}

/// The CPU read one word of the answer.
#[test]
fn an_answer_continues_in_the_middle() {
    let mut board = Board::started();
    board.put(READ_SCRATCHPAD, &[3 << 2]);
    board.request();
    board.read(DATA);
    let mut loaded = board.reload();
    let answer = board.answer();
    assert!(answer.len() > 2, "no answer");
    assert_eq!(loaded.answer(), answer);
}

#[test]
fn syscon_keeps_what_it_knows() {
    let mut board = Board::started();
    board.ask(SET_CLOCK, &[1, 2, 3, 4]);
    board.ask(SET_ALARM, &[5, 6, 7, 8]);
    board.ask(WRITE_SCRATCHPAD, &[0, 9]);
    board.ask(SET_PARAMETER, &[1, 2, 3, 4, 5, 6, 7, 8]);
    board.ask(SET_UMD_POWER, &[1]);
    let buttons = Buttons::default().with(Button::Circle);
    board.port.borrow_mut().set_buttons(buttons);
    board.port.borrow_mut().set_stick(Stick { x: 1, y: 2 });
    board.bus.advance(HALF_SECOND - 1);
    let mut loaded = board.reload();
    assert_eq!(loaded.bus.warnings(), board.bus.warnings());
    assert_eq!(board.bus.warnings().len(), 1);
    assert_eq!(loaded.read(PORT), 0xCF);
    // The clock is one cycle before its next value.
    for board in [&mut board, &mut loaded] {
        board.bus.advance(1);
    }
    for (command, data) in [
        (GET_CLOCK, &[][..]),
        (GET_ALARM, &[]),
        (GET_BUTTONS_AND_STICK, &[]),
        (READ_SCRATCHPAD, &[0]),
        (GET_PARAMETER, &[]),
    ] {
        let answer = board.ask(command, data);
        assert_eq!(loaded.ask(command, data), answer, "{command:#x}");
    }
}

/// The queue has space for 8 words, and syscon gave more.
#[test]
fn a_lost_word_stays_visible() {
    let mut board = Board::started();
    for _ in 0..3 {
        board.put(GET_CLOCK, &[]);
        board.request();
    }
    assert_eq!(board.read(PORT + 0x18) & 1, 1, "no overrun");
    assert_eq!(board.reload().answer(), board.answer());
}
