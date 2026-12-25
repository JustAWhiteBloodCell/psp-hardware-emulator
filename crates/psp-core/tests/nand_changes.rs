use psp_core::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    memory::Memory,
    nand::{self, ChangedPage, IMAGE_SIZE, Nand, NandImage, PAGE_SIZE, PAGES},
};

const STATUS: u32 = 0x1D10_1004;
const COMMAND: u32 = 0x1D10_1008;
const ADDRESS: u32 = 0x1D10_100C;
const DMA_ADDRESS: u32 = 0x1D10_1020;
const DMA_CONTROL: u32 = 0x1D10_1024;
const PAGE_BUFFER: u32 = 0x1FF0_0000;
const SPARE: u32 = 0x1FF0_0900;

/// The image is empty, but this page has only zeros. It is in the block from page 128.
const FULL_PAGE: u32 = 129;

struct Machine {
    bus: Bus,
    nand: Nand,
}

impl Machine {
    fn new() -> Self {
        let mut image = vec![0xFF; IMAGE_SIZE];
        image[FULL_PAGE as usize * PAGE_SIZE..][..PAGE_SIZE].fill(0);
        let mut bus = Bus::new(Memory::new([0; 0x1000]));
        let nand = nand::attach(NandImage::new(image).unwrap(), &mut bus);
        let mut machine = Self { bus, nand };
        machine.write(STATUS, 0x81);
        machine
    }

    fn write(&mut self, at: u32, value: u32) {
        self.bus.write32(PhysAddr(at), value).unwrap();
    }

    /// Starts an operation of the chip, and waits for its end.
    fn run(&mut self, at: u32, value: u32) {
        self.write(at, value);
        self.bus.advance(1_000_000);
    }

    fn write_page(&mut self, page: u32, first: u32, spare: u32) {
        for at in (0..512).step_by(4) {
            self.write(PAGE_BUFFER + at, u32::MAX);
        }
        self.write(PAGE_BUFFER, first);
        self.write(SPARE, spare);
        self.write(DMA_ADDRESS, page << 10);
        self.run(DMA_CONTROL, 0x303);
    }

    fn erase(&mut self, block_page: u32) {
        self.write(COMMAND, 0x60);
        self.write(ADDRESS, block_page << 10);
        self.run(COMMAND, 0xD0);
    }

    fn first_word(&mut self, page: u32) -> u32 {
        self.write(DMA_ADDRESS, page << 10);
        self.run(DMA_CONTROL, 0x301);
        self.bus.read32(PhysAddr(PAGE_BUFFER)).unwrap()
    }

    fn changed_pages(&self) -> Vec<u32> {
        self.nand
            .changes()
            .iter()
            .map(ChangedPage::number)
            .collect()
    }
}

#[test]
fn a_new_image_has_no_changes() {
    assert_eq!(Machine::new().nand.changes(), []);
}

#[test]
fn a_write_changes_one_page_with_its_spare_bytes() {
    let mut machine = Machine::new();
    machine.write_page(PAGES - 1, 0x1234_5678, 0x9ABC_DEF0);
    machine.write_page(3, 0, u32::MAX);
    let changes = machine.nand.changes();
    assert_eq!(machine.changed_pages(), [3, PAGES - 1]);
    let bytes = changes[1].bytes();
    assert_eq!(bytes[..5], [0x78, 0x56, 0x34, 0x12, 0xFF]);
    // The page ECC is between the data and the other spare bytes.
    assert_eq!(bytes[516..521], [0xF0, 0xDE, 0xBC, 0x9A, 0]);
}

/// The IPL erases many empty blocks at each start.
#[test]
fn an_erase_changes_only_the_pages_that_are_not_empty() {
    let mut machine = Machine::new();
    machine.erase(0);
    assert_eq!(machine.changed_pages(), []);
    machine.erase(128);
    let changes = machine.nand.changes();
    assert_eq!(machine.changed_pages(), [FULL_PAGE]);
    assert_eq!(changes[0].bytes(), &[0xFF; PAGE_SIZE]);
}

/// The second run continues, so its changes also contain the first ones.
#[test]
fn a_new_machine_continues_with_the_changes() {
    let mut first = Machine::new();
    first.write_page(3, 0x1234_5678, 0);
    first.erase(128);
    let mut second = Machine::new();
    second.nand.apply(&first.nand.changes());
    assert_eq!(second.first_word(3), 0x1234_5678);
    assert_eq!(second.first_word(FULL_PAGE), u32::MAX);
    assert_eq!(second.nand.changes(), first.nand.changes());
    second.write_page(9, 0, 0);
    assert_eq!(second.changed_pages(), [3, 9, FULL_PAGE]);
}

#[test]
fn a_page_outside_the_chip_does_not_exist() {
    assert!(ChangedPage::new(PAGES - 1, [0; PAGE_SIZE]).is_some());
    assert!(ChangedPage::new(PAGES, [0; PAGE_SIZE]).is_none());
}

/// The program can then see that the chip has new data.
#[test]
fn the_chip_counts_only_the_operations_that_change_a_page() {
    let mut machine = Machine::new();
    assert_eq!(machine.nand.write_count(), 0);
    machine.erase(0);
    assert_eq!(machine.nand.write_count(), 0, "the block is empty");
    machine.write_page(3, 5, 6);
    let after_write = machine.nand.write_count();
    assert!(after_write > 0);
    machine.first_word(3);
    assert_eq!(machine.nand.write_count(), after_write, "a read");
    machine.erase(0);
    assert!(machine.nand.write_count() > after_write);
}
