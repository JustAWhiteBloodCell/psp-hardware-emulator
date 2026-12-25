use crate::device::{check, load, save, write};
use psp_core::{
    ata_drive::AtaDrive,
    device::{Device, Narrow},
    disc::{Disc, SECTOR_SIZE, SectorError},
    fault::Fault,
    memory::Memory,
    saved_state::{StateError, StateFile},
    umd::Umd,
};
use std::{cell::RefCell, rc::Rc};

const SIZE: u32 = 0x10;
const TASK: [(u32, u32); 4] = [(0x0E, 0x0A), (0x05, 0x40), (0x06, 0), (0x07, 0xA0)];
const USE_DMA: (u32, u32) = (0x01, 1);
const INQUIRY: [u8; 12] = [0x12, 0, 0, 0, 56, 0, 0, 0, 0, 0, 0, 0];
const DISC_CHECK: [u8; 12] = [0xF1, 1, 0x10, 0, 0, 0, 0, 8, 0, 0, 0, 0];
const CACHE_SELECT: [u8; 12] = [0x55, 0x10, 0, 0, 0, 0, 0, 0, 22, 0, 0, 0];
const MODE_SELECT: [u8; 12] = [0x55, 0x11, 0, 0, 0, 0, 0, 0, 28, 0, 0, 0];
const RETURN_DRIVE_DATA: [u8; 12] = [0xFD, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];
const READ: [u8; 12] = [0x28, 0, 0, 0, 0, 5, 0, 0, 2, 0, 0, 0];
const REQUEST_SENSE: [u8; 12] = [0x03, 0, 0, 0, 18, 0, 0, 0, 0, 0, 0, 0];

/// An invented disc. All bytes of a sector are its number plus this value.
#[derive(Clone, Copy)]
struct TestDisc {
    sectors: u32,
    first: u8,
}

const DISC: TestDisc = TestDisc {
    sectors: 20,
    first: 3,
};

impl Disc for TestDisc {
    fn sector_count(&self) -> u32 {
        self.sectors
    }

    fn read_sector(
        &mut self,
        number: u32,
        bytes: &mut [u8; SECTOR_SIZE],
    ) -> Result<(), SectorError> {
        if number >= self.sectors {
            return Err(SectorError::Missing);
        }
        bytes.fill(number as u8 + self.first);
        Ok(())
    }
}

fn with(disc: TestDisc) -> AtaDrive {
    let mut drive = AtaDrive::default();
    drive.insert(Box::new(disc));
    drive.set_disc_power(true);
    drive
}

fn drive() -> AtaDrive {
    with(DISC)
}

fn set(drive: &mut AtaDrive, offset: u32, width: Narrow, value: u32) {
    let memory = &mut Memory::local_ram();
    let result = drive.write_narrow(offset, width, value, memory);
    result.unwrap().unwrap();
}

/// Sends the first bytes of a packet.
fn send(drive: &mut AtaDrive, more: &[(u32, u32)], packet: &[u8]) {
    for &(offset, value) in TASK.iter().chain(more) {
        set(drive, offset, Narrow::Bits8, value);
    }
    data(drive, packet);
}

fn data(drive: &mut AtaDrive, bytes: &[u8]) {
    for pair in bytes.as_chunks().0 {
        let value = u16::from_le_bytes(*pair).into();
        set(drive, 0, Narrow::Bits16, value);
    }
}

fn read_data(drive: &mut AtaDrive) -> u32 {
    drive.read_narrow(0, Narrow::Bits16).unwrap().unwrap()
}

#[test]
fn a_packet_continues_in_the_middle() {
    let mut drive = drive();
    send(&mut drive, &[], &REQUEST_SENSE[..6]);
    let mut loaded = load(self::drive(), &save(&mut drive)).unwrap();
    data(&mut loaded, &REQUEST_SENSE[6..]);
    assert_eq!(read_data(&mut loaded), 0x70, "the answer");
    check(SIZE, self::drive, drive);
}

#[test]
fn an_answer_continues_in_the_middle() {
    let mut drive = drive();
    send(&mut drive, &[], &INQUIRY);
    assert_eq!(read_data(&mut drive), 5);
    assert_eq!(drive.warnings().len(), 1);
    check(SIZE, self::drive, drive);
}

#[test]
fn the_longest_answer_continues() {
    let mut drive = drive();
    send(&mut drive, &[], &[0xFC, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
    let mut loaded = load(self::drive(), &save(&mut drive)).unwrap();
    assert_eq!(read_data(&mut loaded), 0);
}

/// The firmware asks for the reason of the last error with a new packet.
#[test]
fn the_drive_keeps_its_last_error() {
    let mut drive = AtaDrive::default();
    send(&mut drive, &[], &[0; 12]);
    let mut loaded = load(AtaDrive::default(), &save(&mut drive)).unwrap();
    send(&mut loaded, &[], &REQUEST_SENSE);
    let answer: Vec<u32> = (0..9).map(|_| read_data(&mut loaded)).collect();
    assert_eq!([answer[1], answer[6]], [2, 0x023A], "no disc");
    check(SIZE, AtaDrive::default, drive);
}

#[test]
fn settings_continue_in_the_middle() {
    for (packet, size) in [
        (MODE_SELECT, 28),
        (CACHE_SELECT, 22),
        (RETURN_DRIVE_DATA, 256),
    ] {
        let mut drive = drive();
        send(&mut drive, &[], &packet);
        let mut loaded = load(self::drive(), &save(&mut drive)).unwrap();
        data(&mut loaded, &vec![0; size - 2]);
        let mut loaded = load(self::drive(), &save(&mut loaded)).unwrap();
        let status = loaded.read_narrow(0x07, Narrow::Bits8);
        assert_eq!(status, Some(Ok(0x48)), "not complete");
        data(&mut loaded, &[0; 2]);
        let status = loaded.read_narrow(0x07, Narrow::Bits8);
        assert_eq!(status, Some(Ok(0x40)), "complete");
        check(SIZE, self::drive, drive);
    }
}

/// The controller did not get the sectors yet.
#[test]
fn sectors_and_a_check_wait_for_the_controller() {
    let mut drive = drive();
    send(&mut drive, &[USE_DMA], &READ);
    let mut loaded = load(self::drive(), &save(&mut drive)).unwrap();
    let sectors = loaded.send_sectors().unwrap();
    assert_eq!(sectors, [[8; SECTOR_SIZE], [9; SECTOR_SIZE]].concat());
    // The drive still uses DMA, so it accepts the check.
    for (offset, value) in TASK {
        set(&mut loaded, offset, Narrow::Bits8, value);
    }
    data(&mut loaded, &DISC_CHECK);
    let mut loaded = load(self::drive(), &save(&mut loaded)).unwrap();
    assert!(loaded.send_disc_check().is_some());
}

/// Pin 25 does not change after the load, so the drive must know it.
#[test]
fn the_drive_keeps_the_power_of_the_disc() {
    let mut without_power = drive();
    without_power.set_disc_power(false);
    let mut loaded = load(without_power, &save(&mut drive())).unwrap();
    send(&mut loaded, &[], &[0; 12]);
    let status = loaded.read_narrow(0x07, Narrow::Bits8);
    assert_eq!(status, Some(Ok(0x40)), "ready");
}

/// The state does not contain the disc.
#[test]
fn a_state_needs_its_disc() {
    let bytes = save(&mut drive());
    let more = TestDisc {
        sectors: 21,
        ..DISC
    };
    let other = TestDisc { first: 4, ..DISC };
    for drive in [with(more), with(other), AtaDrive::default()] {
        let error = load(drive, &bytes).err().unwrap();
        assert!(error.to_string().contains("disc"), "{error}");
    }
    assert!(load(drive(), &bytes).is_ok());
    let without = save(&mut AtaDrive::default());
    assert!(load(drive(), &without).is_err());
}

/// The controller has a handle to the drive, and each of the two has its own slot.
struct Controller {
    umd: Umd,
    drive: Rc<RefCell<AtaDrive>>,
}

impl Controller {
    fn new() -> Self {
        let drive = Rc::new(RefCell::new(AtaDrive::default()));
        Self {
            umd: Umd::new(drive.clone()),
            drive,
        }
    }
}

impl Device for Controller {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.umd.read(offset)
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        self.umd.write(offset, value, memory)
    }

    fn interrupts(&self) -> u64 {
        self.umd.interrupts()
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        self.umd.state(file)?;
        self.drive.state(file)
    }
}

#[test]
fn the_controller_keeps_its_registers() {
    let mut controller = Controller::new();
    let settings = [(0x08, 1), (0x28, 0x10), (0x28, 1), (0x38, 4), (0x90, 5)];
    write(&mut controller, &settings);
    for offset in (0x40..0x90).step_by(4) {
        write(&mut controller, &[(offset, offset + 1)]);
    }
    write(&mut controller, &[(0x10, 0x101)]);
    assert_ne!(controller.interrupts(), 0);
    let loaded = load(Controller::new(), &save(&mut controller)).unwrap();
    assert_eq!(loaded.umd.warnings(), controller.umd.warnings());
    assert_eq!(loaded.umd.warnings().len(), 1);
    check(0x94, Controller::new, controller);
}
