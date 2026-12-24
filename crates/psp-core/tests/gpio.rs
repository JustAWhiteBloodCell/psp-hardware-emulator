use psp_core::{device::Device, fault::Fault, gpio::Gpio, memory::Memory};

const OUTPUT_ENABLE: u32 = 0x00;
const READ: u32 = 0x04;
const SET: u32 = 0x08;
const CLEAR: u32 = 0x0C;
const INPUT_ENABLE: u32 = 0x40;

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
fn an_unknown_register_is_a_fault() {
    let mut board = Board::new(0);
    let fault = Fault::Register {
        device: "GPIO",
        offset: 0x10,
    };
    assert_eq!(board.0.read(0x10), Err(fault));
    assert_eq!(board.0.write(0x10, 0, &mut board.1), Err(fault));
}
