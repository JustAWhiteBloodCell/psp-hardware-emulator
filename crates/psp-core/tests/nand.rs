use psp_core::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    fault::Fault,
    memory::Memory,
    nand::{self, IMAGE_SIZE, NandImage, PAGE_SIZE},
};

const DEVICE: &str = "NAND";
const REGISTERS: u32 = 0x1D10_1000;
const CONTROL: u32 = REGISTERS;
const STATUS: u32 = REGISTERS + 0x04;
const COMMAND: u32 = REGISTERS + 0x08;
const ADDRESS: u32 = REGISTERS + 0x0C;
const RESET: u32 = REGISTERS + 0x14;
const DMA_ADDRESS: u32 = REGISTERS + 0x20;
const DMA_CONTROL: u32 = REGISTERS + 0x24;
const DMA_STATUS: u32 = REGISTERS + 0x28;
const INTERRUPT: u32 = REGISTERS + 0x38;
const SERIAL_DATA: u32 = REGISTERS + 0x300;
const PAGE_BUFFER: u32 = 0x1FF0_0000;
const PAGE_ECC: u32 = 0x1FF0_0800;
const SPARE: u32 = 0x1FF0_0900;
const READ_PAGE: u32 = 0x301;
const PAGE: usize = 129;
const LONGER_THAN_AN_ERASE: u32 = 1_000_000;

/// Byte N of the test page contains N, and all other bytes are 0xFF.
struct Machine(Bus);

impl Machine {
    fn new() -> Self {
        let mut image = vec![0xFF; IMAGE_SIZE];
        for (n, byte) in image[PAGE * PAGE_SIZE..][..PAGE_SIZE]
            .iter_mut()
            .enumerate()
        {
            *byte = n as u8;
        }
        let mut bus = Bus::new(Memory::new([0; 0x1000]));
        nand::attach(NandImage::new(image).unwrap(), &mut bus);
        Self(bus)
    }

    fn read(&mut self, at: u32) -> u32 {
        self.0.read32(PhysAddr(at)).unwrap()
    }

    fn write(&mut self, at: u32, value: u32) {
        self.0.write32(PhysAddr(at), value).unwrap();
    }

    fn write_fault(&mut self, at: u32, value: u32) -> Fault {
        self.0.write32(PhysAddr(at), value).unwrap_err()
    }

    /// Starts an operation of the chip, and waits for its end.
    fn run(&mut self, at: u32, value: u32) {
        self.write(at, value);
        self.0.advance(LONGER_THAN_AN_ERASE);
        assert_eq!(self.read(STATUS) & 1, 1);
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}

#[test]
fn an_image_must_have_the_size_of_the_chip() {
    assert!(NandImage::new(vec![0; IMAGE_SIZE]).is_some());
    assert!(NandImage::new(vec![0; IMAGE_SIZE - 1]).is_none());
}

#[test]
fn a_dma_read_puts_the_page_in_the_buffers() {
    let mut nand = Machine::new();
    assert_eq!(nand.read(STATUS) & 1, 1);
    nand.write(DMA_ADDRESS, (PAGE as u32) << 10);
    nand.run(DMA_CONTROL, READ_PAGE);
    assert_eq!(nand.read(DMA_CONTROL) & 1, 0);
    assert_eq!(nand.read(DMA_STATUS), 0);
    assert_eq!(nand.read(PAGE_BUFFER), 0x0302_0100);
    assert_eq!(nand.read(PAGE_BUFFER + 508), 0xFFFE_FDFC);
    assert_eq!(nand.read(PAGE_ECC), 0x0302_0100);
    assert_eq!(nand.read(SPARE), 0x0706_0504);
    assert_eq!(nand.read(SPARE + 8), 0x0F0E_0D0C);
}

#[test]
fn a_dma_read_after_the_last_page_is_a_fault() {
    let mut nand = Machine::new();
    nand.write(DMA_ADDRESS, 65535 << 10);
    nand.run(DMA_CONTROL, READ_PAGE);
    assert_eq!(nand.read(PAGE_BUFFER), u32::MAX);
    for address in [65536 << 10, 1] {
        let fault = nand.write_fault(DMA_ADDRESS, address);
        assert_eq!(fault, unsupported("the page address", address));
    }
}

/// The 1.50 IPL waits for this pair of bits. See docs/hardware/nand.md#interrupt
#[test]
fn the_end_of_a_transfer_sets_the_event_next_to_its_enable_bit() {
    let mut nand = Machine::new();
    nand.write(INTERRUPT, 0x200);
    nand.run(DMA_CONTROL, READ_PAGE);
    assert_eq!(nand.read(INTERRUPT), 0x202);
    assert_eq!(nand.0.interrupts(), 1 << 20);
}

#[test]
fn a_1_clears_an_event_and_a_0_keeps_it() {
    let mut nand = Machine::new();
    nand.run(DMA_CONTROL, READ_PAGE);
    nand.write(INTERRUPT, 0x300);
    assert_eq!(nand.read(INTERRUPT), 0x302);
    nand.write(INTERRUPT, 0x302);
    assert_eq!(nand.read(INTERRUPT), 0x300);
    assert_eq!(nand.0.interrupts(), 0);
}

#[test]
fn an_event_with_no_enable_bit_does_not_use_the_line() {
    let mut nand = Machine::new();
    nand.write(INTERRUPT, 0x100);
    nand.run(DMA_CONTROL, READ_PAGE);
    assert_eq!(nand.read(INTERRUPT), 0x102);
    assert_eq!(nand.0.interrupts(), 0);
}

#[test]
fn direct_commands_give_serial_data() {
    let mut nand = Machine::new();
    nand.run(COMMAND, 0xFF);
    nand.write(COMMAND, 0x70);
    assert_eq!(nand.read(SERIAL_DATA), 0x40);

    nand.write(COMMAND, 0x90);
    nand.write(ADDRESS, 0);
    assert_eq!([(); 2].map(|()| nand.read(SERIAL_DATA)), [0xEC, 0x75]);

    nand.write(COMMAND, 0x50);
    nand.write(ADDRESS, (PAGE as u32) << 10);
    let spare = [0x0302_0100, 0x0706_0504, 0x0B0A_0908, 0x0F0E_0D0C];
    assert_eq!([(); 4].map(|()| nand.read(SERIAL_DATA)), spare);
    nand.write(RESET, 1);
}

/// See docs/hardware/nand.md#status-of-the-chip
#[test]
fn the_status_of_the_chip_follows_the_write_protection() {
    let mut nand = Machine::new();
    for (register, status) in [(0x80, 0xC0), (0, 0x40)] {
        nand.write(STATUS, register);
        nand.write(COMMAND, 0x70);
        assert_eq!(nand.read(SERIAL_DATA), status);
    }
}

#[test]
fn serial_data_without_a_command_is_a_fault() {
    let mut nand = Machine::new();
    nand.write(COMMAND, 0x70);
    nand.write(RESET, 1);
    let fault = nand.0.read32(PhysAddr(SERIAL_DATA)).unwrap_err();
    assert_eq!(fault, unsupported("more serial data after command", 0x70));
}

#[test]
fn write_protection_and_ecc_bits_stay() {
    let mut nand = Machine::new();
    assert_eq!(nand.read(STATUS), 0x01);
    nand.write(STATUS, 0x81);
    assert_eq!(nand.read(STATUS), 0x81);
    nand.write(CONTROL, 0x3_0000);
    assert_eq!(nand.read(CONTROL), 0x3_0000);
}

#[test]
fn operations_that_we_do_not_emulate_are_faults() {
    let mut nand = Machine::new();
    for (at, value, what) in [
        (COMMAND, 0x80, "command"),
        (DMA_CONTROL, 0x103, "the DMA operation"),
        (CONTROL, 1, "the control value"),
        (STATUS, 2, "the status value"),
        (INTERRUPT, 4, "the interrupt value"),
        (RESET, 0, "the reset value"),
    ] {
        assert_eq!(nand.write_fault(at, value), unsupported(what, value));
    }
    let register = |offset| Fault::Register {
        device: DEVICE,
        offset,
    };
    assert_eq!(nand.write_fault(REGISTERS + 0x10, 0), register(0x10));
    let buffer = Fault::Register {
        device: "NAND buffer",
        offset: 0x90C,
    };
    assert_eq!(nand.0.read32(PhysAddr(SPARE + 12)), Err(buffer));
}

#[test]
fn the_unknown_register_keeps_only_the_value_of_the_ipl() {
    let mut nand = Machine::new();
    nand.write(REGISTERS + 0x200, 0x0B04_0205);
    assert_eq!(nand.read(REGISTERS + 0x200), 0x0B04_0205);
    let fault = unsupported("the value of register 0x200:", 0x0B06_0309);
    assert_eq!(nand.write_fault(REGISTERS + 0x200, 0x0B06_0309), fault);
}

/// Page 129 is in block 4, which has the pages 128 to 159.
const BLOCK_PAGE: u32 = 128;
const WRITES_PERMITTED: u32 = 0x81;

#[test]
fn an_erase_sets_all_bytes_of_one_block() {
    let mut nand = Machine::new();
    nand.write(STATUS, WRITES_PERMITTED);
    nand.write(COMMAND, 0x60);
    nand.write(ADDRESS, BLOCK_PAGE << 10);
    nand.run(COMMAND, 0xD0);
    nand.write(COMMAND, 0x70);
    assert_eq!(nand.read(SERIAL_DATA), 0xC0);

    nand.write(DMA_ADDRESS, (PAGE as u32) << 10);
    nand.run(DMA_CONTROL, READ_PAGE);
    assert_eq!(nand.read(PAGE_BUFFER), u32::MAX);
    assert_eq!(nand.read(SPARE + 8), u32::MAX);
}

#[test]
fn an_erase_keeps_the_other_blocks() {
    let mut nand = Machine::new();
    nand.write(STATUS, WRITES_PERMITTED);
    for block_page in [BLOCK_PAGE - 32, BLOCK_PAGE + 32] {
        nand.write(COMMAND, 0x60);
        nand.write(ADDRESS, block_page << 10);
        nand.run(COMMAND, 0xD0);
    }
    nand.write(DMA_ADDRESS, (PAGE as u32) << 10);
    nand.run(DMA_CONTROL, READ_PAGE);
    assert_eq!(nand.read(PAGE_BUFFER), 0x0302_0100);
}

#[test]
fn an_incorrect_erase_is_a_fault() {
    let mut nand = Machine::new();
    let no_address = unsupported("command", 0xD0);
    assert_eq!(nand.write_fault(COMMAND, 0xD0), no_address);

    nand.write(COMMAND, 0x60);
    let not_first = unsupported("an erase that starts at page", PAGE as u32);
    let address = (PAGE as u32) << 10;
    assert_eq!(nand.write_fault(ADDRESS, address), not_first);

    nand.write(ADDRESS, BLOCK_PAGE << 10);
    let protected = unsupported("an erase with write protection at page", BLOCK_PAGE);
    assert_eq!(nand.write_fault(COMMAND, 0xD0), protected);
}

const WRITE_PAGE: u32 = 0x303;
const EMPTY_PAGE: u32 = 200;

/// Do the sequence of the 1.50 IPL. See docs/hardware/nand.md#write-with-dma
fn write_page(nand: &mut Machine, page: u32, data: u32, spare: [u32; 3]) {
    nand.write(STATUS, WRITES_PERMITTED);
    for at in (0..512).step_by(4) {
        nand.write(PAGE_BUFFER + at, data);
    }
    for (at, value) in (SPARE..).step_by(4).zip(spare) {
        nand.write(at, value);
    }
    nand.write(DMA_ADDRESS, page << 10);
    nand.run(DMA_CONTROL, WRITE_PAGE);
}

fn read_page(nand: &mut Machine, page: u32) {
    nand.write(DMA_ADDRESS, page << 10);
    nand.run(DMA_CONTROL, READ_PAGE);
}

#[test]
fn a_dma_write_puts_the_buffers_in_the_page() {
    let mut nand = Machine::new();
    nand.write(INTERRUPT, 0x200);
    nand.write(PAGE_ECC, 0xFF12_3456);
    write_page(&mut nand, EMPTY_PAGE, 0x89AB_CDEF, [1, 2, 3]);
    assert_eq!(nand.read(DMA_CONTROL) & 1, 0);
    assert_eq!(nand.read(DMA_STATUS), 0);
    assert_eq!(nand.read(INTERRUPT), 0x202);

    read_page(&mut nand, EMPTY_PAGE + 1);
    assert_eq!(nand.read(PAGE_BUFFER), u32::MAX);
    read_page(&mut nand, EMPTY_PAGE);
    assert_eq!(nand.read(PAGE_BUFFER), 0x89AB_CDEF);
    assert_eq!(nand.read(PAGE_BUFFER + 508), 0x89AB_CDEF);
    assert_eq!(nand.read(PAGE_ECC), 0xFF12_3456);
    assert_eq!([0, 4, 8].map(|at| nand.read(SPARE + at)), [1, 2, 3]);
}

/// Writes a page with these words in a page of zeros. Gives the ECC that the controller makes.
fn made_page_ecc(words: &[(u32, u32)]) -> u32 {
    let mut nand = Machine::new();
    nand.write(CONTROL, 0x2_0000);
    write_page(&mut nand, EMPTY_PAGE, 0, [0; 3]);
    for &(number, value) in words {
        nand.write(PAGE_BUFFER + number * 4, value);
    }
    nand.write(PAGE_ECC, u32::MAX);
    nand.write(DMA_ADDRESS, (EMPTY_PAGE + 1) << 10);
    nand.run(DMA_CONTROL, WRITE_PAGE);
    read_page(&mut nand, EMPTY_PAGE + 1);
    nand.read(PAGE_ECC)
}

/// The values are calculated by hand from the table in docs/hardware/nand.md#ecc.
#[test]
fn the_controller_makes_the_page_ecc() {
    let one_bit = [
        ((0, 1), 0x55_5555),
        ((0, 1 << 1), 0x59_5555),
        ((0, 1 << 2), 0x65_5555),
        ((0, 1 << 4), 0x95_5555),
        ((0, 1 << 8), 0x55_5556),
        ((1, 1), 0x55_5565),
        ((64, 1), 0x56_5555),
        ((127, 1 << 31), 0xAA_AAAA),
    ];
    for (word, expected) in one_bit {
        assert_eq!(made_page_ecc(&[word]), expected, "{word:X?}");
    }
    assert_eq!(made_page_ecc(&[(0, 1), (127, 1 << 31)]), 0xFF_FFFF);
}

#[test]
fn the_page_ecc_of_equal_bytes_is_0() {
    let all_ones: Vec<_> = (0..128).map(|number| (number, u32::MAX)).collect();
    assert_eq!(made_page_ecc(&all_ones), 0);
    assert_eq!(made_page_ecc(&[]), 0);
}

#[test]
fn a_write_cannot_change_a_0_to_a_1() {
    let mut nand = Machine::new();
    write_page(&mut nand, EMPTY_PAGE, 0xFF00_FF00, [0xF0; 3]);
    write_page(&mut nand, EMPTY_PAGE, 0xFFFF_0000, [0x3C; 3]);
    read_page(&mut nand, EMPTY_PAGE);
    assert_eq!(nand.read(PAGE_BUFFER), 0xFF00_0000);
    assert_eq!(nand.read(SPARE), 0x30);
}

#[test]
fn a_write_with_write_protection_is_a_fault() {
    let mut nand = Machine::new();
    nand.write(DMA_ADDRESS, EMPTY_PAGE << 10);
    let protected = unsupported("a write with write protection at page", EMPTY_PAGE);
    assert_eq!(nand.write_fault(DMA_CONTROL, WRITE_PAGE), protected);
}
