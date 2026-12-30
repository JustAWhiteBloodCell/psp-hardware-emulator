use psp_core::{
    ata_drive::AtaDrive,
    device::{Device, Narrow},
    disc::{Disc, Region, SECTOR_SIZE, SectorError},
    fault::Fault,
    memory::Memory,
};

const DEVICE: &str = "ATA drive";
const DATA: u32 = 0x00;
const REASON: u32 = 0x02;
const STATUS: u32 = 0x07;
const ALTERNATE_STATUS: u32 = 0x0E;

/// The writes of the driver before a packet. See docs/hardware/umd.md#packets
const TASK: [(u32, u32); 8] = [
    (0x0E, 0x0A),
    (0x01, 0x00),
    (0x02, 0x00),
    (0x06, 0x00),
    (0x03, 0x00),
    (0x04, 0x00),
    (0x05, 0x40),
    (0x07, 0xA0),
];
const TEST_UNIT_READY: [u8; 12] = [0; 12];
const REQUEST_SENSE: [u8; 12] = [0x03, 0, 0, 0, 18, 0, 0, 0, 0, 0, 0, 0];
const ERROR: u32 = 0x01;
const INQUIRY: [u8; 12] = [0x12, 0, 0, 0, 56, 0, 0, 0, 0, 0, 0, 0];

const READ_STRUCTURE: [u8; 12] = [0xAD, 0, 0, 0, 0, 0, 0, 0, 0, 32, 0, 0];
/// The driver of 2.50 sends this one.
const READ_LONG_STRUCTURE: [u8; 12] = [0xAD, 0, 0, 0, 0, 0, 0, 0, 0, 36, 0, 0];
const DISC_TYPE: [u8; 12] = [0xF0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
/// The driver of 2.50 asks for the type at the first sector.
const TYPE_OF_FIRST_SECTOR: [u8; 12] = [0xF0, 0, 0, 1, 0, 3, 0, 0, 0, 0, 0, 0];
const DISC_CHECK: [u8; 12] = [0xF1, 1, 0x10, 0, 0, 0, 0, 8, 0, 0, 0, 0];
/// The driver of 2.50 sends this one.
const NEWER_DISC_CHECK: [u8; 12] = [0xF1, 0, 0x10, 0, 0, 0, 0, 8, 0, 0, 0, 0];
const AFTER_CHECK: [u8; 12] = [0xF7, 0, 0x40, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const MODE_SENSE: [u8; 12] = [0x5A, 8, 0x1A, 0, 0, 0, 0, 0, 28, 0, 0, 0];
/// The driver of 6.61 sends this one first, and gets the complete length from the answer.
const SHORT_MODE_SENSE: [u8; 12] = [0x5A, 8, 0x1A, 0, 0, 0, 0, 0, 8, 0, 0, 0];
/// The driver of 2.50 also reads the settings of the cache.
const CACHE_SENSE: [u8; 12] = [0x5A, 8, 8, 0, 0, 0, 0, 0, 22, 0, 0, 0];
const MODE_SELECT: [u8; 12] = [0x55, 0x11, 0, 0, 0, 0, 0, 0, 28, 0, 0, 0];
/// The driver of 2.50 also writes the settings of the cache.
const CACHE_SELECT: [u8; 12] = [0x55, 0x10, 0, 0, 0, 0, 0, 0, 22, 0, 0, 0];
const NEWER_MODE_SELECT: [u8; 12] = [0x55, 0x10, 0, 0, 0, 0, 0, 0, 28, 0, 0, 0];
/// The name is ours. The driver of 2.50 sends this packet and keeps the answer.
const DRIVE_DATA: [u8; 12] = [0xFC, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];
const DISC_PACKETS: [[u8; 12]; 13] = [
    READ_STRUCTURE,
    READ_LONG_STRUCTURE,
    DISC_TYPE,
    TYPE_OF_FIRST_SECTOR,
    DISC_CHECK,
    NEWER_DISC_CHECK,
    AFTER_CHECK,
    MODE_SENSE,
    SHORT_MODE_SENSE,
    CACHE_SENSE,
    MODE_SELECT,
    NEWER_MODE_SELECT,
    CACHE_SELECT,
];

const REGION: Region = Region {
    code: 0x1234,
    flags: 0x5678,
};

/// An invented disc with this number of sectors and one region.
struct TestDisc(u32);

impl Disc for TestDisc {
    fn sector_count(&self) -> u32 {
        self.0
    }

    /// Each byte of a sector has the number of the sector. The host cannot read sector 9.
    fn read_sector(
        &mut self,
        number: u32,
        bytes: &mut [u8; SECTOR_SIZE],
    ) -> Result<(), SectorError> {
        if number >= self.0 {
            return Err(SectorError::Missing);
        }
        bytes.fill(number as u8);
        if number == 9 {
            Err(SectorError::Unreadable)
        } else {
            Ok(())
        }
    }

    fn regions(&self) -> Vec<Region> {
        vec![REGION]
    }
}

struct Drive(AtaDrive, Memory);

impl Drive {
    fn new() -> Self {
        Self(AtaDrive::default(), Memory::new([0; 0x1000]))
    }

    fn with_disc(sector_count: u32) -> Self {
        let mut drive = Self::new();
        drive.0.insert(Box::new(TestDisc(sector_count)));
        drive.0.set_disc_power(true);
        drive
    }

    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.0.read_narrow(offset, Narrow::Bits8).unwrap()
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.0
            .write_narrow(offset, Narrow::Bits8, value, &mut self.1)
            .unwrap()
    }

    fn read_data(&mut self) -> Result<u32, Fault> {
        self.0.read_narrow(DATA, Narrow::Bits16).unwrap()
    }

    fn write_data(&mut self, value: u32) -> Result<(), Fault> {
        self.0
            .write_narrow(DATA, Narrow::Bits16, value, &mut self.1)
            .unwrap()
    }

    fn start(&mut self) {
        for (offset, value) in TASK {
            assert_eq!(self.write(offset, value), Ok(()), "{offset:#x}");
        }
    }

    fn send(&mut self, packet: [u8; 12]) -> Result<(), Fault> {
        self.start();
        self.write_packet(packet)
    }

    /// The controller, and not the CPU, gets the data of this packet.
    fn send_with_dma(&mut self, packet: [u8; 12]) -> Result<(), Fault> {
        self.start();
        // The features come before the command, but the drive reads them at the packet.
        self.write(0x01, 1).unwrap();
        self.write_packet(packet)
    }

    fn write_packet(&mut self, packet: [u8; 12]) -> Result<(), Fault> {
        packet
            .chunks(2)
            .try_for_each(|pair| self.write_data(u32::from(pair[0]) | u32::from(pair[1]) << 8))
    }

    /// Read the answer to a packet with the byte order of the bus.
    fn receive(&mut self, size: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        while bytes.len() < size {
            assert_eq!(self.state(), (0b10, 0x48));
            let value = self.read_data().unwrap();
            bytes.extend([value as u8, (value >> 8) as u8]);
        }
        assert_eq!(self.state(), (0b11, 0x40));
        bytes
    }

    fn state(&mut self) -> (u32, u32) {
        let status = self.read(STATUS).unwrap();
        assert_eq!(self.read(ALTERNATE_STATUS), Ok(status));
        (self.read(REASON).unwrap(), status)
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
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
fn it_shows_the_atapi_signature_at_the_start() {
    let mut drive = Drive::new();
    let registers = [
        (0x02, 0x01),
        (0x03, 0x01),
        (0x04, 0x14),
        (0x05, 0xEB),
        (0x06, 0),
    ];
    for (offset, value) in registers {
        assert_eq!(drive.read(offset), Ok(value));
    }
    assert_eq!(drive.state(), (1, 0));
}

#[test]
fn it_waits_for_a_packet_of_12_bytes() {
    let mut drive = Drive::new();
    drive.start();
    for _ in 0..5 {
        assert_eq!(drive.state(), (0b01, 0x48));
        drive.write_data(0x12).unwrap();
    }
    assert_eq!(drive.state(), (0b01, 0x48));
}

#[test]
fn inquiry_gives_56_bytes_of_an_optical_drive() {
    let mut drive = Drive::new();
    // The second one shows that the drive is ready again.
    for _ in 0..2 {
        drive.send(INQUIRY).unwrap();
        for index in 0..28 {
            assert_eq!(drive.state(), (0b10, 0x48));
            let expected = if index == 0 { 0x0005 } else { 0 };
            assert_eq!(drive.read_data(), Ok(expected));
        }
        assert_eq!(drive.state(), (0b11, 0x40));
    }
}

/// See docs/hardware/umd.md#refusal
#[test]
fn without_a_disc_the_drive_is_not_ready() {
    let mut drive = Drive::new();
    drive.send(TEST_UNIT_READY).unwrap();
    assert_eq!(drive.state(), (0b11, 0x41));
    assert_eq!(drive.read(ERROR), Ok(0x20));

    drive.send(REQUEST_SENSE).unwrap();
    let mut expected = [0; 18];
    expected[0] = 0x70;
    expected[2] = 0x02;
    expected[7] = 10;
    expected[12] = 0x3A;
    expected[13] = 0x02;
    assert_eq!(drive.receive(18), expected);
    assert_eq!(drive.read(ERROR), Ok(0));
}

#[test]
fn the_drive_gives_an_error_only_one_time() {
    let mut drive = Drive::new();
    drive.send(TEST_UNIT_READY).unwrap();
    for (key, code) in [(0x02, 0x3A), (0, 0)] {
        drive.send(REQUEST_SENSE).unwrap();
        let sense = drive.receive(18);
        assert_eq!((sense[2], sense[12]), (key, code));
    }
}

#[test]
fn a_software_reset_clears_the_error() {
    let mut drive = Drive::new();
    drive.send(TEST_UNIT_READY).unwrap();
    drive.write(ALTERNATE_STATUS, 0x04).unwrap();
    drive.write(ALTERNATE_STATUS, 0x00).unwrap();
    drive.send(REQUEST_SENSE).unwrap();
    assert_eq!(drive.receive(18)[2], 0);
}

#[test]
fn the_invented_answer_gives_a_warning() {
    let mut drive = Drive::new();
    assert_eq!(drive.0.warnings().len(), 0);
    drive.send(INQUIRY).unwrap();
    let warnings = drive.0.warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].what, "invented the answer to packet");
    assert_eq!(warnings[0].value, 0x12);
}

#[test]
fn a_zero_after_the_packet_has_no_effect() {
    let mut drive = Drive::new();
    drive.send(INQUIRY).unwrap();
    assert_eq!(drive.write(0x08, 0), Ok(()));
    assert_eq!(drive.state(), (0b10, 0x48));
    let fault = unsupported("the register value", 1);
    assert_eq!(drive.write(0x08, 1), Err(fault));
}

#[test]
fn a_different_packet_is_a_fault() {
    let mut read = INQUIRY;
    read[0] = 0x2A;
    let fault = unsupported("the packet", 0x2A);
    assert_eq!(Drive::new().send(read), Err(fault));
    let mut short = INQUIRY;
    short[4] = 36;
    let fault = unsupported("the packet", 0x12);
    assert_eq!(Drive::new().send(short), Err(fault));
}

/// The driver of 2.50 sets this limit. See docs/hardware/umd.md#packets
#[test]
fn a_larger_limit_for_the_transfer_has_no_effect() {
    let mut drive = Drive::with_disc(20);
    let mut task = TASK;
    task[6].1 = 0x80;
    for (offset, value) in task {
        assert_eq!(drive.write(offset, value), Ok(()), "{offset:#x}");
    }
    for bytes in INQUIRY.chunks(2) {
        let value = u32::from(bytes[0]) | u32::from(bytes[1]) << 8;
        drive.write_data(value).unwrap();
    }
    assert_eq!(drive.receive(56).len(), 56);
}

#[test]
fn an_unknown_value_is_a_fault() {
    for (offset, known) in TASK {
        let value = known ^ 0x10;
        let fault = unsupported("the register value", value);
        assert_eq!(Drive::new().write(offset, value), Err(fault));
    }
}

#[test]
fn a_command_during_a_packet_is_a_fault() {
    let mut drive = Drive::new();
    drive.start();
    let fault = unsupported("a command during a packet", 0xA0);
    assert_eq!(drive.write(0x07, 0xA0), Err(fault));
}

#[test]
fn data_without_a_transfer_is_a_fault() {
    let mut drive = Drive::new();
    let fault = unknown_register(DATA);
    assert_eq!(drive.read_data(), Err(fault));
    assert_eq!(drive.write_data(0), Err(fault));
    drive.start();
    assert_eq!(drive.read_data(), Err(fault));
}

#[test]
fn all_other_accesses_are_faults() {
    let mut drive = Drive::new();
    for offset in [0x00, 0x01, 0x08] {
        assert_eq!(drive.read(offset), Err(unknown_register(offset)));
    }
    assert_eq!(drive.0.read_narrow(STATUS, Narrow::Bits16), None);
    assert_eq!(drive.0.read(0x0C), Err(unknown_register(0x0C)));
    // The signature is gone after a command.
    drive.send(INQUIRY).unwrap();
    assert_eq!(drive.read(0x04), Err(unknown_register(0x04)));
}

#[test]
fn a_software_reset_ends_a_packet_and_shows_the_signature() {
    let mut drive = Drive::new();
    drive.start();
    drive.write_data(0x12).unwrap();
    assert_eq!(drive.write(ALTERNATE_STATUS, 0x04), Ok(()));
    assert_eq!(drive.write(ALTERNATE_STATUS, 0x00), Ok(()));
    assert_eq!(drive.state(), (1, 0));
    assert_eq!(drive.read(0x05), Ok(0xEB));
    assert_eq!(drive.send(INQUIRY), Ok(()));
}

#[test]
fn a_drive_with_a_disc_is_ready() {
    let mut drive = Drive::with_disc(1);
    drive.send(TEST_UNIT_READY).unwrap();
    assert_eq!(drive.state(), (0b11, 0x40));
    drive.send(REQUEST_SENSE).unwrap();
    assert_eq!(drive.receive(18)[2], 0);
}

/// See docs/hardware/umd.md#disc
#[test]
fn read_structure_gives_the_last_sector() {
    let mut expected = [0; 40];
    expected[4] = 0x80;
    expected[13..16].copy_from_slice(&[0x04, 0x23, 0x45]);
    // The driver reads a header of 4 bytes, and then the length in the packet.
    for (packet, size) in [(READ_STRUCTURE, 36), (READ_LONG_STRUCTURE, 40)] {
        let mut drive = Drive::with_disc(0x12346);
        drive.send(packet).unwrap();
        assert_eq!(drive.receive(size), expected[..size]);
    }
}

#[test]
fn a_disc_with_too_many_sectors_is_a_fault() {
    let maximum = 0x100_0000 - 0x3_0000;
    assert_eq!(Drive::with_disc(maximum).send(READ_STRUCTURE), Ok(()));
    let fault = unsupported("the number of sectors", maximum + 1);
    let mut drive = Drive::with_disc(maximum + 1);
    assert_eq!(drive.send(READ_STRUCTURE), Err(fault));
}

#[test]
fn the_type_of_the_disc_is_one_byte() {
    let mut drive = Drive::with_disc(1);
    drive.send(DISC_TYPE).unwrap();
    assert_eq!(drive.receive(1), [0x08, 0]);
}

#[test]
fn the_type_of_the_first_sector_has_two_bytes() {
    let mut drive = Drive::with_disc(1);
    drive.send(TYPE_OF_FIRST_SECTOR).unwrap();
    assert_eq!(drive.receive(2), [0x08, 0]);
    assert_eq!(drive.0.warnings().len(), 1);
}

#[test]
fn the_driver_can_read_and_write_the_settings() {
    let mut drive = Drive::with_disc(1);
    drive.send(MODE_SENSE).unwrap();
    let mut expected = [0; 28];
    expected[1] = 26;
    assert_eq!(drive.receive(28), expected);

    for (packet, size) in [
        (MODE_SELECT, 28),
        (NEWER_MODE_SELECT, 28),
        (CACHE_SELECT, 22),
    ] {
        drive.send(packet).unwrap();
        for _ in 0..size / 2 {
            assert_eq!(drive.state(), (0, 0x48));
            drive.write_data(0xFFFF).unwrap();
        }
        assert_eq!(drive.state(), (0b11, 0x40));
    }
    drive.send(AFTER_CHECK).unwrap();
    assert_eq!(drive.state(), (0b11, 0x40));
}

#[test]
fn a_short_answer_with_the_settings_has_the_complete_length() {
    let mut drive = Drive::with_disc(1);
    drive.send(SHORT_MODE_SENSE).unwrap();
    assert_eq!(drive.receive(8), [0, 26, 0, 0, 0, 0, 0, 0]);
    assert_eq!(drive.state(), (0b11, 0x40));
}

#[test]
fn the_driver_can_read_the_settings_of_the_cache() {
    let mut drive = Drive::with_disc(1);
    drive.send(CACHE_SENSE).unwrap();
    let mut expected = [0; 22];
    expected[1] = 20;
    assert_eq!(drive.receive(22), expected);
}

#[test]
fn the_drive_gives_256_unknown_bytes() {
    let mut drive = Drive::with_disc(1);
    drive.send(DRIVE_DATA).unwrap();
    assert_eq!(drive.receive(256), [0; 256]);
    assert_eq!(drive.0.warnings()[0].value, 0xFC);
}

/// The driver of 2.50 does this after a sleep. See docs/hardware/umd.md#disc
#[test]
fn the_driver_can_send_the_256_bytes_back() {
    let mut packet = DRIVE_DATA;
    packet[0] = 0xFD;
    let mut drive = Drive::with_disc(1);
    drive.send(packet).unwrap();
    for _ in 0..128 {
        assert_eq!(drive.state(), (0, 0x48));
        drive.write_data(0).unwrap();
    }
    assert_eq!(drive.state(), (0b11, 0x40));
    assert_eq!(drive.0.warnings()[0].what, "did no work for packet");
}

#[test]
fn the_controller_gets_the_data_of_the_disc_check() {
    let mut drive = Drive::with_disc(1);
    assert_eq!(drive.0.send_disc_check(), None);
    drive.send_with_dma(DISC_CHECK).unwrap();
    assert_eq!(drive.state(), (0b10, 0x48));
    assert_eq!(drive.read_data(), Err(unknown_register(DATA)));
    assert_eq!(drive.0.send_disc_check(), Some(vec![REGION]));
    assert_eq!(drive.state(), (0b11, 0x40));
    assert_eq!(drive.0.send_disc_check(), None);
}

#[test]
fn only_the_disc_check_and_reads_use_dma() {
    let mut drive = Drive::with_disc(1);
    let fault = unsupported("the packet without DMA", 0xF1);
    assert_eq!(drive.send(DISC_CHECK), Err(fault));
    let fault = unsupported("the packet without DMA", 0x28);
    assert_eq!(Drive::with_disc(20).send(read(0, 1)), Err(fault));
    let mut drive = Drive::with_disc(1);
    let fault = unsupported("the packet with DMA", 0x12);
    assert_eq!(drive.send_with_dma(INQUIRY), Err(fault));
}

#[test]
fn a_packet_for_a_disc_is_an_error_without_a_disc() {
    for packet in DISC_PACKETS {
        let mut drive = Drive::new();
        let result = if packet[0] == DISC_CHECK[0] {
            drive.send_with_dma(packet)
        } else {
            drive.send(packet)
        };
        assert_eq!(result, Ok(()));
        assert_eq!(drive.state(), (0b11, 0x41), "{packet:x?}");
        assert_eq!(drive.read(ERROR), Ok(0x20));
    }
}

#[test]
fn each_invented_answer_and_each_ignored_packet_gives_a_warning() {
    let expected = [
        (READ_STRUCTURE, "invented the answer to packet"),
        (DISC_TYPE, "invented the answer to packet"),
        (MODE_SENSE, "invented the answer to packet"),
        (AFTER_CHECK, "did no work for packet"),
        (MODE_SELECT, "did no work for packet"),
    ];
    for (packet, what) in expected {
        let mut drive = Drive::with_disc(1);
        drive.send(packet).unwrap();
        let warnings = drive.0.warnings();
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].what, what);
        assert_eq!(warnings[0].value, u32::from(packet[0]));
    }
}

fn read(first: u32, count: u16) -> [u8; 12] {
    let mut packet = [0x28, 0, 0, 0, 0, 0, 0, 0, 0, 0xE0, 0, 0];
    packet[2..6].copy_from_slice(&first.to_be_bytes());
    packet[7..9].copy_from_slice(&count.to_be_bytes());
    packet
}

/// See docs/hardware/umd.md#sectors
#[test]
fn the_controller_gets_the_sectors_of_a_read() {
    let mut drive = Drive::with_disc(0x201);
    for (first, count) in [(0x1FF, 2), (4, 1)] {
        assert_eq!(drive.0.send_sectors(), None);
        drive.send_with_dma(read(first, count)).unwrap();
        assert_eq!(drive.state(), (0b10, 0x48));
        assert_eq!(drive.read_data(), Err(unknown_register(DATA)));
        assert_eq!(drive.0.send_disc_check(), None);
        let sectors = drive.0.send_sectors().unwrap();
        assert_eq!(sectors.len(), usize::from(count) * SECTOR_SIZE);
        for (number, sector) in (first..).zip(sectors.chunks(SECTOR_SIZE)) {
            assert!(sector.iter().all(|byte| *byte == number as u8));
        }
        assert_eq!(drive.state(), (0b11, 0x40));
    }
}

/// The driver of 2.71 sets these bits. See docs/hardware/umd.md#disc
#[test]
fn the_upper_bits_of_byte_1_do_not_change_a_read() {
    let mut drive = Drive::with_disc(20);
    drive.send_with_dma(read(4, 2)).unwrap();
    let sectors = drive.0.send_sectors();
    assert!(sectors.is_some() && drive.0.warnings().is_empty());
    let mut packet = read(4, 2);
    packet[1] = 0xF8;
    drive.send_with_dma(packet).unwrap();
    assert_eq!(drive.0.send_sectors(), sectors);
    let warnings = drive.0.warnings();
    assert_eq!(warnings[0].what, "ignored the bits in byte 1 of a read:");
    assert_eq!(warnings[0].value, 0xF8);
}

#[test]
fn a_sector_that_the_drive_cannot_read_is_an_error_of_the_packet() {
    let mut drive = Drive::with_disc(20);
    let errors = [
        (read(20, 1), 0x05, 0x21),
        (read(18, 3), 0x05, 0x21),
        (read(u32::MAX, 2), 0x05, 0x21),
        (read(8, 2), 0x03, 0x11),
    ];
    for (packet, key, code) in errors {
        drive.send_with_dma(packet).unwrap();
        assert_eq!(drive.state(), (0b11, 0x41));
        assert_eq!(drive.0.send_sectors(), None);
        assert_eq!(drive.read(ERROR), Ok(u32::from(key) << 4));
        drive.write(0x01, 0).unwrap();
        drive.send(REQUEST_SENSE).unwrap();
        let sense = drive.receive(18);
        assert_eq!((sense[2], sense[12]), (key, code));
    }
}

/// See docs/hardware/umd.md#removal
#[test]
fn a_removal_during_a_transfer_gives_a_warning() {
    let mut drive = Drive::with_disc(20);
    drive.send_with_dma(read(3, 1)).unwrap();
    drive.0.remove();
    let warnings = drive.0.warnings();
    let what = "removed the disc in a transfer, with the status";
    let [warning] = &warnings[..] else {
        panic!("{warnings:?}");
    };
    assert_eq!((&*warning.what, warning.value), (what, 0x48));
    // The drive read the sector before.
    assert_eq!(drive.0.send_sectors(), Some(vec![3; SECTOR_SIZE]));

    drive.send_with_dma(read(3, 1)).unwrap();
    assert_eq!(drive.read(ERROR), Ok(0x20));
}

#[test]
fn the_two_packets_for_the_disc_check_give_the_same_data() {
    for packet in [DISC_CHECK, NEWER_DISC_CHECK] {
        let mut drive = Drive::with_disc(1);
        drive.send_with_dma(packet).unwrap();
        assert_eq!(drive.0.send_disc_check(), Some(vec![REGION]), "{packet:x?}");
        let fault = unsupported("the packet without DMA", 0xF1);
        assert_eq!(drive.send(packet), Err(fault));
    }
}

/// The controller then has no data for its command, and this is a fault.
#[test]
fn a_removal_ends_the_disc_check_without_data() {
    let mut drive = Drive::with_disc(1);
    drive.send_with_dma(DISC_CHECK).unwrap();
    drive.0.remove();
    assert_eq!(drive.0.send_disc_check(), None);
}

#[test]
fn a_removal_between_two_packets_gives_no_warning() {
    let mut drive = Drive::with_disc(1);
    drive.send(TEST_UNIT_READY).unwrap();
    assert_eq!(drive.state(), (0b11, 0x40));
    drive.0.remove();
    assert_eq!(drive.0.warnings(), []);
    drive.send(TEST_UNIT_READY).unwrap();
    assert_eq!(drive.state(), (0b11, 0x41));
}

#[test]
fn a_read_without_a_disc_is_an_error() {
    let mut drive = Drive::new();
    drive.send_with_dma(read(0, 1)).unwrap();
    assert_eq!(drive.state(), (0b11, 0x41));
    assert_eq!(drive.read(ERROR), Ok(0x20));
}

#[test]
fn a_read_with_an_unknown_option_is_a_fault() {
    let fault = unsupported("the packet", 0x28);
    assert_eq!(Drive::with_disc(20).send_with_dma(read(0, 0)), Err(fault));
    for index in [1, 6, 10, 11] {
        let mut packet = read(0, 1);
        packet[index] = 1;
        assert_eq!(Drive::with_disc(20).send_with_dma(packet), Err(fault));
    }
}

/// See docs/hardware/umd.md#refusal
#[test]
fn a_drive_can_refuse_a_disc_that_is_not_genuine() {
    let mut drive = Drive::with_disc(1);
    drive.0.refuse_discs();
    drive.send(TEST_UNIT_READY).unwrap();
    assert_eq!(drive.state(), (0b11, 0x40));

    drive.send_with_dma(DISC_CHECK).unwrap();
    assert_eq!(drive.state(), (0b11, 0x41));
    assert_eq!(drive.0.send_disc_check(), None);
    assert_eq!(drive.read(ERROR), Ok(0x90));
    drive.write(0x01, 0).unwrap();
    drive.send(REQUEST_SENSE).unwrap();
    let sense = drive.receive(18);
    assert_eq!((sense[2], sense[12]), (0x09, 0x05));
}

#[test]
fn a_drive_that_refuses_discs_still_tells_that_there_is_no_disc() {
    let mut drive = Drive::new();
    drive.0.refuse_discs();
    drive.send_with_dma(DISC_CHECK).unwrap();
    assert_eq!(drive.read(ERROR), Ok(0x20));
}

/// See docs/hardware/umd.md#disc-power
#[test]
fn a_drive_finds_no_disc_while_the_disc_has_no_power() {
    let mut drive = Drive::with_disc(1);
    drive.0.set_disc_power(false);
    drive.send(TEST_UNIT_READY).unwrap();
    assert_eq!(drive.read(ERROR), Ok(0x20));
    drive.send_with_dma(read(0, 1)).unwrap();
    assert_eq!(drive.read(ERROR), Ok(0x20));

    drive.0.set_disc_power(true);
    drive.write(0x01, 0).unwrap();
    drive.send(TEST_UNIT_READY).unwrap();
    assert_eq!(drive.state(), (0b11, 0x40));
}

const GET_POWER: [u8; 12] = [0x4A, 1, 0, 0, 4, 0, 0, 0, 8, 0, 0, 0];
const SLEEP: [u8; 12] = [0x1B, 1, 0, 0, 0x50, 0, 0, 0, 0, 0, 0, 0];

/// See docs/hardware/umd.md#sleep-of-the-drive
#[test]
fn the_drive_tells_when_it_sleeps() {
    for mut drive in [Drive::new(), Drive::with_disc(1)] {
        drive.send(GET_POWER).unwrap();
        assert_eq!(drive.receive(8), [0, 6, 2, 4, 0, 1, 0, 0], "active");
        drive.send(SLEEP).unwrap();
        assert_eq!(drive.state(), (0b11, 0x40));
        drive.send(GET_POWER).unwrap();
        assert_eq!(drive.receive(8), [0, 6, 2, 4, 1, 5, 0, 0], "asleep");
    }
}

#[test]
fn a_drive_that_sleeps_refuses_other_packets() {
    let mut drive = Drive::with_disc(1);
    drive.send(SLEEP).unwrap();
    let fault = |command| Err(unsupported("a packet during the sleep", command));
    assert_eq!(drive.send(TEST_UNIT_READY), fault(0));
    let mut drive = Drive::with_disc(1);
    drive.send(SLEEP).unwrap();
    assert_eq!(drive.send_with_dma(read(0, 1)), fault(0x28));
}

#[test]
fn a_software_reset_ends_the_sleep_of_the_drive() {
    let mut drive = Drive::with_disc(1);
    drive.send(SLEEP).unwrap();
    drive.write(0x0E, 4).unwrap();
    drive.write(0x0E, 0).unwrap();
    drive.send(TEST_UNIT_READY).unwrap();
    assert_eq!(drive.state(), (0b11, 0x40));
}

#[test]
fn a_different_power_packet_is_a_fault() {
    for (index, value) in [(1, 0), (4, 0x10)] {
        for packet in [GET_POWER, SLEEP] {
            let mut packet = packet;
            packet[index] = value;
            let fault = unsupported("the packet", packet[0].into());
            assert_eq!(Drive::new().send(packet), Err(fault));
        }
    }
}
