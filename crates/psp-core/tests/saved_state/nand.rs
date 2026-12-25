use psp_core::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    crypto::sha1::sha1,
    memory::Memory,
    nand::{self, IMAGE_SIZE, Nand, NandImage, PAGES},
    saved_state::{StateError, StateFile},
};

const REGISTERS: u32 = 0x1D10_1000;
const STATUS: u32 = REGISTERS + 0x04;
const COMMAND: u32 = REGISTERS + 0x08;
const ADDRESS: u32 = REGISTERS + 0x0C;
const DMA_ADDRESS: u32 = REGISTERS + 0x20;
const DMA_CONTROL: u32 = REGISTERS + 0x24;
const SERIAL_DATA: u32 = REGISTERS + 0x300;
const PAGE_BUFFER: u32 = 0x1FF0_0000;
const READ_PAGE: u32 = 0x301;
const WRITE_PAGE: u32 = 0x303;
const ERASE: u32 = 0x60;
const START_ERASE: u32 = 0xD0;

const PAGE: u32 = 0x1234;
const BLOCK: u32 = 0x2340;
const LONGER_THAN_AN_ERASE: u32 = 1_000_000;

struct Board {
    bus: Bus,
    nand: Nand,
}

impl Board {
    /// All bytes of the image are 0x5A.
    fn new() -> Self {
        let mut bus = Bus::new(Memory::local_ram());
        let image = NandImage::new(vec![0x5A; IMAGE_SIZE]).unwrap();
        let nand = nand::attach(image, &mut bus);
        Self { bus, nand }
    }

    fn write(&mut self, at: u32, value: u32) {
        self.bus.write32(PhysAddr(at), value).unwrap();
    }

    /// Starts an operation of the chip, and waits for its end.
    fn run(&mut self, at: u32, value: u32) {
        self.write(at, value);
        self.bus.advance(LONGER_THAN_AN_ERASE);
    }

    fn read(&mut self, at: u32) -> u32 {
        self.bus.read32(PhysAddr(at)).unwrap()
    }

    /// Writes zeros to the page, and starts to erase a block.
    fn changed() -> Self {
        let mut board = Self::new();
        for (at, value) in [
            (REGISTERS, 1 << 17),
            (STATUS, 1 << 7),
            (REGISTERS + 0x38, 0x300),
            (REGISTERS + 0x200, 0x0B04_0205),
            (DMA_ADDRESS, PAGE << 10),
            (DMA_CONTROL, WRITE_PAGE),
            (PAGE_BUFFER + 8, 0x1122_3344),
            (COMMAND, ERASE),
            (ADDRESS, BLOCK << 10),
        ] {
            board.run(at, value);
        }
        board
    }

    fn save(&mut self) -> Vec<u8> {
        let mut file = StateFile::save();
        self.bus.state(&mut file).unwrap();
        file.into_bytes().unwrap()
    }

    fn load(mut self, bytes: &[u8]) -> Result<Self, StateError> {
        let mut file = StateFile::load(bytes)?;
        self.bus.state(&mut file)?;
        file.end()?;
        Ok(self)
    }

    /// The buffer, the registers and the interrupt.
    fn visible(&mut self) -> (Vec<u32>, u64) {
        let buffer = (0..0x200).step_by(4).map(|offset| PAGE_BUFFER + offset);
        let other = [0x00, 0x04, 0x20, 0x24, 0x38, 0x200].map(|offset| REGISTERS + offset);
        let places: Vec<u32> = buffer.chain(other).collect();
        let values = places.into_iter().map(|at| self.read(at)).collect();
        (values, self.bus.interrupts())
    }
}

#[test]
fn the_nand_continues() {
    let mut board = Board::changed();
    let bytes = board.save();
    let mut loaded = Board::new().load(&bytes).unwrap();
    assert_eq!(loaded.save(), bytes, "the second save");
    assert_eq!(loaded.nand.changes(), board.nand.changes());
    let visible = board.visible();
    assert_ne!(visible.1, 0, "no interrupt");
    assert_eq!(loaded.visible(), visible);
    // The erase starts in one process and ends in the other one.
    for board in [&mut board, &mut loaded] {
        board.run(COMMAND, START_ERASE);
        board.run(DMA_CONTROL, READ_PAGE);
    }
    assert_eq!(board.nand.changes().len(), 33);
    assert_eq!(loaded.nand.changes(), board.nand.changes());
    assert_eq!(loaded.visible(), board.visible());
}

/// The state is from the middle of the operation, and its end comes at the same cycle.
#[test]
fn an_active_operation_continues() {
    for (at, value) in [
        (DMA_CONTROL, READ_PAGE),
        (DMA_CONTROL, WRITE_PAGE),
        (COMMAND, START_ERASE),
    ] {
        let mut board = Board::changed();
        board.write(REGISTERS + 0x38, 0x303);
        board.write(at, value);
        board.bus.advance(5000);
        let mut loaded = Board::new().load(&board.save()).unwrap();
        assert_eq!(loaded.visible(), board.visible());
        assert_eq!(loaded.read(STATUS) & 1, 0, "{value:#x}");
        let cycles = [&mut board, &mut loaded].map(|board| {
            (0..LONGER_THAN_AN_ERASE)
                .step_by(10)
                .find(|_| {
                    board.bus.advance(10);
                    board.bus.interrupts() != 0
                })
                .unwrap()
        });
        assert_eq!(cycles[0], cycles[1]);
        assert_eq!(loaded.visible(), board.visible());
        assert_eq!(loaded.nand.changes(), board.nand.changes());
    }
}

/// A page can get its first contents back. It is then equal to the file of the user.
#[test]
fn a_page_with_its_old_contents_does_not_change_the_state() {
    let mut board = Board::changed();
    board.run(COMMAND, START_ERASE);
    board.write(DMA_ADDRESS, BLOCK << 10);
    for at in (0..0x200).step_by(4).chain([0x800, 0x900, 0x904, 0x908]) {
        board.write(PAGE_BUFFER + at, 0x5A5A_5A5A);
    }
    board.write(REGISTERS, 0);
    board.run(DMA_CONTROL, WRITE_PAGE);
    let bytes = board.save();
    assert_eq!(Board::new().load(&bytes).unwrap().save(), bytes);
}

/// The program read a part of the identity of the chip.
#[test]
fn the_serial_data_continues() {
    let mut board = Board::new();
    board.write(COMMAND, 0x90);
    board.write(ADDRESS, 0);
    assert_eq!(board.read(SERIAL_DATA), 0xEC);
    let mut loaded = Board::new().load(&board.save()).unwrap();
    assert_eq!(loaded.read(SERIAL_DATA), 0x75);
    // The chip needs the command to know the meaning of an address.
    loaded.write(ADDRESS, 0);
    assert_eq!(loaded.read(SERIAL_DATA), 0xEC);
}

/// These changes would stay in the image, although the state does not have them.
#[test]
fn a_state_needs_an_image_without_other_changes() {
    let bytes = Board::new().save();
    let error = Board::changed().load(&bytes).err().unwrap();
    assert!(error.to_string().contains("NAND"), "{error}");
}

/// The section has a page number at three places, and all of them are indexes.
#[test]
fn a_page_that_the_chip_does_not_have_is_an_error() {
    let mut data = Board::changed().save();
    data.truncate(data.len() - 20);
    let mut count = 0;
    for number in [PAGE, BLOCK] {
        let places: Vec<usize> = (0..data.len() - 4)
            .rev()
            .take(0x1000)
            .filter(|&at| data[at..at + 4] == number.to_le_bytes())
            .collect();
        for at in places {
            let mut bytes = data.clone();
            bytes[at..at + 4].copy_from_slice(&PAGES.to_le_bytes());
            bytes.extend(sha1(&bytes));
            let error = Board::new().load(&bytes).err().unwrap();
            assert!(matches!(error, StateError::Invalid { .. }), "{error}");
            count += 1;
        }
    }
    assert_eq!(count, 3);
}
