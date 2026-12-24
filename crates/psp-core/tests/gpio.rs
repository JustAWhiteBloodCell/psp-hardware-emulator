use psp_core::{device::Device, fault::Fault, gpio::Gpio, memory::Memory};

const OUTPUT_ENABLE: u32 = 0x00;
const READ: u32 = 0x04;
const SET: u32 = 0x08;
const CLEAR: u32 = 0x0C;
const LEVEL_MODE: u32 = 0x10;
const FALLING_EDGE: u32 = 0x14;
const RISING_EDGE: u32 = 0x18;
const INTERRUPT_ENABLE: u32 = 0x1C;
const INTERRUPT_STATE: u32 = 0x20;
const INTERRUPT_CLEAR: u32 = 0x24;
const INPUT_ENABLE: u32 = 0x40;
const CAPTURE_PINS: u32 = 0x30;
const CAPTURE_ENABLE: u32 = 0x34;
const CAPTURE_STATE: u32 = 0x48;
const GPIO_LINE: u64 = 1 << 4;
const PIN: u32 = 1 << 4;

struct Board(Gpio, Memory);

impl Board {
    fn new(inputs: u32) -> Self {
        Self(Gpio::new(inputs), Memory::new([0; 0x1000]))
    }

    fn write(&mut self, offset: u32, value: u32) {
        self.0.write(offset, value, &mut self.1).unwrap();
    }
}

#[test]
fn an_input_pin_reads_its_signal_only_when_it_is_enabled() {
    let mut board = Board::new(0b11_0000);
    assert_eq!(board.0.read(READ), Ok(0));
    board.write(INPUT_ENABLE, 0b01_0000);
    assert_eq!(board.0.read(INPUT_ENABLE), Ok(0b01_0000));
    assert_eq!(board.0.read(READ), Ok(0b01_0000));
}

#[test]
fn set_and_clear_change_only_the_pins_with_a_1() {
    let mut board = Board::new(0);
    board.write(OUTPUT_ENABLE, 0b111);
    board.write(SET, 0b110);
    board.write(SET, 0b001);
    board.write(CLEAR, 0b010);
    assert_eq!(board.0.read(OUTPUT_ENABLE), Ok(0b111));
    assert_eq!(board.0.read(READ), Ok(0b101));
}

#[test]
fn a_rising_edge_makes_an_interrupt_until_the_program_clears_it() {
    let mut board = Board::new(0);
    board.write(INPUT_ENABLE, PIN);
    board.write(RISING_EDGE, PIN);
    board.write(INTERRUPT_ENABLE, PIN);
    board.0.set_inputs(PIN);
    assert_eq!(board.0.read(INTERRUPT_STATE), Ok(PIN));
    assert_eq!(board.0.interrupts(), GPIO_LINE);
    board.write(INTERRUPT_CLEAR, PIN);
    assert_eq!(board.0.read(INTERRUPT_STATE), Ok(0));
    assert_eq!(board.0.interrupts(), 0);
    board.0.set_inputs(0);
    assert_eq!(board.0.read(INTERRUPT_STATE), Ok(0));
}

#[test]
fn a_falling_edge_has_its_own_selection() {
    let mut board = Board::new(PIN);
    board.write(INPUT_ENABLE, PIN);
    board.write(FALLING_EDGE, PIN);
    board.0.set_inputs(0);
    assert_eq!(board.0.read(INTERRUPT_STATE), Ok(PIN));
}

#[test]
fn a_disabled_interrupt_shows_in_the_state_but_not_on_the_line() {
    let mut board = Board::new(0);
    board.write(INPUT_ENABLE, PIN);
    board.write(RISING_EDGE, PIN);
    board.0.set_inputs(PIN);
    assert_eq!(board.0.read(INTERRUPT_STATE), Ok(PIN));
    assert_eq!(board.0.interrupts(), 0);
}

#[test]
fn the_interrupt_selections_keep_their_values() {
    let mut board = Board::new(0);
    for offset in [FALLING_EDGE, RISING_EDGE, INTERRUPT_ENABLE] {
        board.write(offset, PIN);
        assert_eq!(board.0.read(offset), Ok(PIN), "{offset:#x}");
    }
}

#[test]
fn the_level_mode_is_a_fault() {
    let mut board = Board::new(0);
    board.write(LEVEL_MODE, 0);
    assert_eq!(board.0.read(LEVEL_MODE), Ok(0));
    let fault = Fault::Unsupported {
        device: "GPIO",
        what: "the level mode for pins",
        value: PIN,
    };
    assert_eq!(board.0.write(LEVEL_MODE, PIN, &mut board.1), Err(fault));
}

#[test]
fn no_capture_operates() {
    assert_eq!(Board::new(0).0.read(CAPTURE_STATE), Ok(0));
}

#[test]
fn a_program_can_select_capture_pins_but_not_start_a_capture() {
    let mut board = Board::new(0);
    board.write(CAPTURE_PINS, 0x1F03_0201);
    assert_eq!(board.0.read(CAPTURE_PINS), Ok(0x1F03_0201));
    board.write(CAPTURE_ENABLE, 0);
    assert_eq!(board.0.read(CAPTURE_ENABLE), Ok(0));
    for (offset, what, value) in [
        (CAPTURE_PINS, "the capture pins", 0x20),
        (CAPTURE_ENABLE, "a timer capture for ports", 1),
    ] {
        let fault = Fault::Unsupported {
            device: "GPIO",
            what,
            value,
        };
        assert_eq!(board.0.write(offset, value, &mut board.1), Err(fault));
    }
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut board = Board::new(0);
    let fault = Fault::Register {
        device: "GPIO",
        offset: 0x28,
    };
    assert_eq!(board.0.read(0x28), Err(fault));
    assert_eq!(board.0.write(0x28, 0, &mut board.1), Err(fault));
}
