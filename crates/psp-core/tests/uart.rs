use psp_core::{device::Device, fault::Fault, memory::Memory, uart::Uart};

const NAME: &str = "test UART";
const DATA: u32 = 0x00;
const RECEIVE_ERRORS: u32 = 0x04;
const STATUS: u32 = 0x18;
const LINE_CONTROL: u32 = 0x2C;
const CONTROL: u32 = 0x30;
const INTERRUPT_ENABLE: u32 = 0x38;
const INTERRUPT_CLEAR: u32 = 0x44;
const ON: u32 = 0x301;

struct Board(Uart, Memory);

impl Board {
    fn new() -> Self {
        Self(Uart::new(NAME), Memory::new([0; 0x1000]))
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.0.write(offset, value, &mut self.1)
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: NAME,
        what,
        value,
    }
}

#[test]
fn the_machine_can_take_the_text_one_time() {
    let mut board = Board::new();
    board.write(CONTROL, ON).unwrap();
    for byte in *b"Hi" {
        board.write(DATA, byte.into()).unwrap();
    }
    assert_eq!(board.0.take_output(), b"Hi");
    assert_eq!(board.0.take_output(), b"");
}

#[test]
fn the_setting_registers_keep_their_values() {
    let mut board = Board::new();
    for (offset, value) in [
        (0x24, 0x9C),
        (0x28, 0x30),
        (LINE_CONTROL, 0x70),
        (CONTROL, ON),
        (0x34, 0),
    ] {
        assert_eq!(board.write(offset, value), Ok(()), "{offset:#x}");
        assert_eq!(board.0.read(offset), Ok(value), "{offset:#x}");
    }
}

#[test]
fn the_two_queues_are_always_empty() {
    let mut board = Board::new();
    board.write(CONTROL, ON).unwrap();
    board.write(DATA, 0x41).unwrap();
    assert_eq!(board.0.read(STATUS), Ok(1 << 7 | 1 << 4));
}

#[test]
fn an_interrupt_clear_has_no_effect_and_reads_0() {
    let mut board = Board::new();
    assert_eq!(board.write(INTERRUPT_CLEAR, 0x7FF), Ok(()));
    assert_eq!(board.0.read(INTERRUPT_CLEAR), Ok(0));
}

#[test]
fn text_to_a_uart_that_is_off_is_a_fault() {
    let fault = Err(unsupported("a write while the control value is", 0));
    assert_eq!(Board::new().write(DATA, 0x41), fault);
}

#[test]
fn received_data_and_interrupts_are_faults() {
    let mut board = Board::new();
    let read = unsupported("a read of the empty queue, status", 0x90);
    assert_eq!(board.0.read(DATA), Err(read));
    let enable = unsupported("the interrupt enable value", 0x20);
    assert_eq!(board.write(INTERRUPT_ENABLE, 0x20), Err(enable));
    assert_eq!(board.write(INTERRUPT_ENABLE, 0), Ok(()));
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut board = Board::new();
    let fault = Fault::Register {
        device: NAME,
        offset: 0x48,
    };
    assert_eq!(board.0.read(0x48), Err(fault));
    assert_eq!(board.write(0x48, 0), Err(fault));
}

/// hpremote.prx 1.50 waits for received data in this way. See docs/hardware/uart.md
#[test]
fn the_receive_interrupt_waits_for_data() {
    let mut board = Board::new();
    assert_eq!(board.write(INTERRUPT_ENABLE, 0x10), Ok(()));
    assert_eq!(board.0.read(INTERRUPT_ENABLE), Ok(0x10));
    board.0.advance(1_000_000);
    assert_eq!(board.0.interrupts(), 0);
}

#[test]
fn a_port_with_no_received_data_has_no_receive_errors() {
    let mut board = Board::new();
    assert_eq!(board.0.read(RECEIVE_ERRORS), Ok(0));
    assert_eq!(board.write(RECEIVE_ERRORS, 0), Ok(()));
}
