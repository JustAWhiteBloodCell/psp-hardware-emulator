//! The chip needs time for each operation. See docs/hardware/nand.md#timing

use psp_core::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    fault::Fault,
    memory::Memory,
    nand::{self, IMAGE_SIZE, Nand, NandImage},
};

const REGISTERS: u32 = 0x1D10_1000;
const STATUS: u32 = REGISTERS + 0x04;
const COMMAND: u32 = REGISTERS + 0x08;
const ADDRESS: u32 = REGISTERS + 0x0C;
const RESET: u32 = REGISTERS + 0x14;
const DMA_ADDRESS: u32 = REGISTERS + 0x20;
const DMA_CONTROL: u32 = REGISTERS + 0x24;
const INTERRUPT: u32 = REGISTERS + 0x38;
const SERIAL_DATA: u32 = REGISTERS + 0x300;
const PAGE_BUFFER: u32 = 0x1FF0_0000;

const READ_PAGE: u32 = 0x301;
const WRITE_PAGE: u32 = 0x303;
const START_ERASE: u32 = 0xD0;
const READ_STATUS: u32 = 0x70;
const READ_SPARE: u32 = 0x50;
const RESET_CHIP: u32 = 0xFF;

const BOTH_ENABLED: u32 = 0x300;
const READY_EVENT: u32 = 1;
const TRANSFER_EVENT: u32 = 2;
const LINE: u64 = 1 << 20;

/// The CPU has 222 cycles in one microsecond.
const READ_CYCLES: u32 = 8_080;
const PROGRAM_CYCLES: u32 = 49_674;
const ERASE_CYCLES: u32 = 444_000;
const RESET_CYCLES: u32 = 1_110;

/// All bytes of the image are 0x5A.
struct Board {
    bus: Bus,
    nand: Nand,
}

impl Board {
    /// The two interrupts are enabled, and the chip can erase block 1.
    fn new() -> Self {
        let mut bus = Bus::new(Memory::local_ram());
        let image = NandImage::new(vec![0x5A; IMAGE_SIZE]).unwrap();
        let nand = nand::attach(image, &mut bus);
        let mut board = Self { bus, nand };
        board.write(STATUS, 0x80);
        board.write(INTERRUPT, BOTH_ENABLED);
        board.write(COMMAND, 0x60);
        board.write(ADDRESS, 32 << 10);
        board
    }

    fn read(&mut self, at: u32) -> u32 {
        self.bus.read32(PhysAddr(at)).unwrap()
    }

    fn write(&mut self, at: u32, value: u32) {
        self.bus.write32(PhysAddr(at), value).unwrap();
    }

    fn is_ready(&mut self) -> bool {
        self.read(STATUS) & 1 != 0
    }

    fn events(&mut self) -> u32 {
        self.read(INTERRUPT) & 3
    }

    /// Starts an operation, and examines that it ends with this event after these cycles.
    fn examine_time(&mut self, at: u32, value: u32, cycles: u32, event: u32) {
        self.write(at, value);
        self.bus.advance(cycles - 1);
        assert!(!self.is_ready(), "too early");
        assert_eq!((self.events(), self.bus.interrupts()), (0, 0));
        self.bus.advance(1);
        assert_eq!(self.bus.interrupts(), LINE, "too late");
        assert_eq!(self.events(), event);
        assert!(self.is_ready());
    }
}

#[test]
fn a_read_of_a_page_needs_time() {
    let mut board = Board::new();
    board.examine_time(DMA_CONTROL, READ_PAGE, READ_CYCLES, TRANSFER_EVENT);
}

#[test]
fn a_write_of_a_page_needs_time() {
    let mut board = Board::new();
    board.examine_time(DMA_CONTROL, WRITE_PAGE, PROGRAM_CYCLES, TRANSFER_EVENT);
}

#[test]
fn an_erase_needs_time() {
    let mut board = Board::new();
    board.examine_time(COMMAND, START_ERASE, ERASE_CYCLES, READY_EVENT);
}

#[test]
fn a_reset_of_the_chip_needs_time() {
    let mut board = Board::new();
    board.examine_time(COMMAND, RESET_CHIP, RESET_CYCLES, READY_EVENT);
}

/// A program that does not wait gets the old contents of the buffer.
#[test]
fn the_page_is_in_the_buffer_at_the_end_of_the_transfer() {
    let mut board = Board::new();
    board.write(DMA_CONTROL, READ_PAGE);
    // The transfer has its own copy of the address.
    board.write(DMA_ADDRESS, 1 << 10);
    assert_eq!(board.read(DMA_CONTROL), READ_PAGE);
    assert_eq!(board.read(PAGE_BUFFER), 0);
    board.bus.advance(READ_CYCLES);
    assert_eq!(board.read(DMA_CONTROL), READ_PAGE - 1);
    assert_eq!(board.read(PAGE_BUFFER), 0x5A5A_5A5A);
}

/// The drivers do not wait before the first word, and an event would confuse the 1.50 driver.
/// See docs/hardware/nand.md#time-in-the-drivers
#[test]
fn the_spare_data_is_available_immediately_and_gives_no_event() {
    let mut board = Board::new();
    board.write(COMMAND, READ_SPARE);
    board.write(ADDRESS, 0);
    assert!(!board.is_ready());
    assert_eq!(board.read(SERIAL_DATA), 0x5A5A_5A5A);
    assert!(board.is_ready());
    board.bus.advance(ERASE_CYCLES);
    assert_eq!((board.events(), board.bus.interrupts()), (0, 0));
}

/// Three words of the spare data stay for later.
#[test]
fn a_read_of_old_serial_data_does_not_stop_a_transfer() {
    let mut board = Board::new();
    board.write(COMMAND, READ_SPARE);
    board.write(ADDRESS, 0);
    board.read(SERIAL_DATA);
    board.write(DMA_CONTROL, READ_PAGE);
    board.read(SERIAL_DATA);
    assert!(!board.is_ready());
    board.bus.advance(READ_CYCLES);
    assert_eq!(board.events(), TRANSFER_EVENT);
}

#[test]
fn the_status_of_the_chip_shows_an_erase_and_does_not_stop_it() {
    let mut board = Board::new();
    board.write(COMMAND, START_ERASE);
    board.write(COMMAND, READ_STATUS);
    assert_eq!(board.read(SERIAL_DATA), 0x80, "busy");
    assert!(!board.is_ready());
    board.bus.advance(ERASE_CYCLES);
    board.write(COMMAND, READ_STATUS);
    assert_eq!(board.read(SERIAL_DATA), 0xC0, "ready");
    assert_eq!(board.events(), READY_EVENT);
    assert_eq!(board.nand.changes().len(), 32);
}

/// No source tells the result of these accesses, or we do not emulate it.
#[test]
fn new_work_while_the_chip_is_busy_is_a_fault() {
    for (at, value, what) in [
        (COMMAND, RESET_CHIP, "this command while the chip is busy:"),
        (COMMAND, READ_SPARE, "this command while the chip is busy:"),
        (ADDRESS, 0, "an address while the chip is busy:"),
        (RESET, 1, "a controller reset while the chip is busy:"),
        (DMA_CONTROL, READ_PAGE, "a transfer while the chip is busy:"),
    ] {
        let mut board = Board::new();
        board.write(COMMAND, START_ERASE);
        let fault = Fault::Unsupported {
            device: "NAND",
            what,
            value,
        };
        assert_eq!(board.bus.write32(PhysAddr(at), value), Err(fault));
    }
}
