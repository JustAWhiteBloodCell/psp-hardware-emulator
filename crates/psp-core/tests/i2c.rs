use psp_core::{
    clock_generator::ClockGenerator, device::Device, fault::Fault, i2c::I2c, memory::Memory,
};

const STATUS: u32 = 0x00;
const COMMAND: u32 = 0x04;
const LENGTH: u32 = 0x08;
const DATA: u32 = 0x0C;
const SPEED_1: u32 = 0x10;
const SPEED_2: u32 = 0x14;
const ENABLE: u32 = 0x1C;
const INTERRUPT_STATE: u32 = 0x28;
const INTERRUPT_ENABLE: u32 = 0x2C;

const WRITE: u32 = 0x85;
const WRITE_AND_STOP: u32 = 0x87;
const READ: u32 = 0x8A;
const CLOCK_WRITE: u32 = 0xD2;
const CLOCK_READ: u32 = 0xD3;
const CODEC_WRITE: u32 = 0x34;
const I2C_LINE: u64 = 1 << 12;

struct Board(I2c, Memory);

impl Board {
    fn new() -> Self {
        let clock = ClockGenerator::new([0x11, 0x22, 0x33]);
        let mut board = Self(I2c::new(clock), Memory::new([0; 0x1000]));
        board.write(ENABLE, 1);
        board
    }

    fn write(&mut self, offset: u32, value: u32) {
        self.0.write(offset, value, &mut self.1).unwrap();
    }

    fn write_fault(&mut self, offset: u32, value: u32) -> Fault {
        self.0.write(offset, value, &mut self.1).unwrap_err()
    }

    /// Put the address byte and the data in the queue. The length does not count the address.
    fn queue(&mut self, bytes: &[u32]) {
        self.write(LENGTH, bytes.len() as u32 - 1);
        for byte in bytes {
            self.write(DATA, *byte);
        }
    }

    fn clock_registers(&mut self) -> [u32; 3] {
        self.send(&[CLOCK_WRITE, 0]);
        self.send(&[CLOCK_READ]);
        self.write(LENGTH, 15);
        self.write(COMMAND, READ);
        let bytes: Vec<u32> = (0..16).map(|_| self.0.read(DATA).unwrap()).collect();
        [bytes[1], bytes[2], bytes[3]]
    }

    fn send(&mut self, bytes: &[u32]) {
        self.queue(bytes);
        self.write(COMMAND, WRITE);
    }
}

fn unsupported(device: &'static str, what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device,
        what,
        value,
    }
}

#[test]
fn a_read_gives_the_number_of_clock_registers_and_their_values() {
    let mut board = Board::new();
    board.send(&[CLOCK_WRITE, 0]);
    board.send(&[CLOCK_READ]);
    board.write(LENGTH, 15);
    board.write(COMMAND, READ);
    let bytes: Vec<u32> = (0..16).map(|_| board.0.read(DATA).unwrap()).collect();
    assert_eq!(bytes[..4], [3, 0x11, 0x22, 0x33]);
    assert_eq!(bytes[4..], [0; 12]);
}

/// The 2.50 IPL reads each register with this sequence. See docs/hardware/i2c.md#clock-generator
#[test]
fn a_command_of_0x80_or_more_selects_one_clock_register() {
    let mut board = Board::new();
    for (command, value) in [(0x80, 0x11), (0x81, 0x22), (0x82, 0x33)] {
        board.send(&[CLOCK_WRITE, command]);
        board.send(&[CLOCK_READ]);
        board.write(LENGTH, 0);
        board.write(COMMAND, READ);
        assert_eq!(board.0.read(DATA), Ok(value), "{command:#x}");
    }
    assert_eq!(board.clock_registers(), [0x11, 0x22, 0x33]);
}

#[test]
fn a_read_of_one_clock_register_has_one_byte() {
    let mut board = Board::new();
    board.send(&[CLOCK_WRITE, 0x81]);
    board.send(&[CLOCK_READ]);
    board.write(LENGTH, 1);
    let fault = unsupported(
        "clock generator",
        "a read of one register with this number of bytes:",
        2,
    );
    assert_eq!(board.write_fault(COMMAND, READ), fault);
}

/// The 1.50 IPL writes to one register with this sequence. See docs/hardware/i2c.md
#[test]
fn a_write_changes_one_clock_register() {
    let mut board = Board::new();
    board.queue(&[CLOCK_WRITE, 0x82, 0x44]);
    board.write(COMMAND, WRITE_AND_STOP);
    assert_eq!(board.0.read(INTERRUPT_STATE), Ok(1));
    assert_eq!(board.clock_registers(), [0x11, 0x22, 0x44]);
    board.queue(&[CLOCK_WRITE, 0x81, 0x18]);
    board.write(COMMAND, WRITE_AND_STOP);
    assert_eq!(board.clock_registers(), [0x11, 0x18, 0x44]);
}

#[test]
fn a_write_to_a_different_clock_register_is_a_fault() {
    for command in [0x80, 0x83, 0xFF] {
        let mut board = Board::new();
        board.queue(&[CLOCK_WRITE, command, 0]);
        let fault = unsupported("clock generator", "a write with the command", command);
        assert_eq!(board.write_fault(COMMAND, WRITE_AND_STOP), fault);
    }
}

#[test]
fn a_transfer_makes_an_event_until_the_program_clears_it() {
    let mut board = Board::new();
    board.write(INTERRUPT_ENABLE, 1);
    assert_eq!(board.0.read(INTERRUPT_STATE), Ok(0));
    board.send(&[CLOCK_WRITE, 0]);
    assert_eq!(board.0.read(INTERRUPT_STATE), Ok(1));
    assert_eq!(board.0.interrupts(), I2C_LINE);
    assert_eq!(board.0.read(STATUS), Ok(0));
    board.write(INTERRUPT_STATE, 1);
    assert_eq!(board.0.read(INTERRUPT_STATE), Ok(0));
    assert_eq!(board.0.interrupts(), 0);
}

#[test]
fn a_disabled_event_does_not_use_the_interrupt_line() {
    let mut board = Board::new();
    board.send(&[CLOCK_WRITE, 0]);
    assert_eq!(board.0.interrupts(), 0);
}

#[test]
fn the_port_is_never_busy() {
    let mut board = Board::new();
    board.write(SPEED_1, 4);
    board.write(SPEED_2, 4);
    board.write(LENGTH, 1);
    for (offset, value) in [(SPEED_1, 4), (SPEED_2, 4), (LENGTH, 1), (ENABLE, 1)] {
        assert_eq!(board.0.read(offset), Ok(value), "{offset:#x}");
    }
    assert_eq!(board.0.read(COMMAND), Ok(0));
}

#[test]
fn a_chip_that_we_do_not_emulate_is_a_fault() {
    let mut board = Board::new();
    board.queue(&[0x20, 0]);
    let fault = unsupported("I2C", "the chip address", 0x20);
    assert_eq!(board.write_fault(COMMAND, WRITE), fault);
}

#[test]
fn an_unknown_clock_command_is_a_fault() {
    let mut board = Board::new();
    board.queue(&[CLOCK_WRITE, 0x83]);
    let fault = unsupported("clock generator", "the command", 0x83);
    assert_eq!(board.write_fault(COMMAND, WRITE), fault);
}

#[test]
fn a_length_that_does_not_agree_with_the_data_is_a_fault() {
    let mut board = Board::new();
    board.queue(&[CLOCK_WRITE, 0]);
    board.write(LENGTH, 2);
    let fault = unsupported("I2C", "the length", 2);
    assert_eq!(board.write_fault(COMMAND, WRITE), fault);
}

#[test]
fn an_unknown_command_is_a_fault() {
    let fault = unsupported("I2C", "the command", 0x86);
    assert_eq!(Board::new().write_fault(COMMAND, 0x86), fault);
}

#[test]
fn a_read_of_an_empty_queue_is_a_fault() {
    let fault = unsupported("I2C", "a read of an empty queue after command", 0);
    assert_eq!(Board::new().0.read(DATA), Err(fault));
}

#[test]
fn the_audio_codec_accepts_its_43_registers() {
    let mut board = Board::new();
    for (register, value) in [(0, 0), (15, 1), (42, 0x1FF)] {
        board.queue(&[CODEC_WRITE, register << 1 | value >> 8, value & 0xFF]);
        board.write(COMMAND, WRITE_AND_STOP);
    }
}

#[test]
fn an_unknown_register_of_the_audio_codec_is_a_fault() {
    let mut board = Board::new();
    board.queue(&[CODEC_WRITE, 56 << 1, 0]);
    let fault = board.write_fault(COMMAND, WRITE_AND_STOP);
    assert_eq!(fault, unsupported("audio codec", "the register", 56));
}

#[test]
fn the_audio_codec_accepts_the_last_register_of_a_newer_chip() {
    let mut board = Board::new();
    board.queue(&[CODEC_WRITE, 55 << 1, 0]);
    board.write(COMMAND, WRITE_AND_STOP);
}

#[test]
fn an_audio_codec_write_with_an_incorrect_length_is_a_fault() {
    let mut board = Board::new();
    board.queue(&[CODEC_WRITE, 0]);
    let fault = board.write_fault(COMMAND, WRITE_AND_STOP);
    let expected = unsupported("audio codec", "a write with this number of bytes:", 1);
    assert_eq!(fault, expected);
}
