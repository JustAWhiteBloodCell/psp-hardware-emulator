use psp_core::{
    ata_drive::AtaDrive,
    device::{Device, Narrow},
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

struct Drive(AtaDrive, Memory);

impl Drive {
    fn new() -> Self {
        Self(AtaDrive::default(), Memory::new([0; 0x1000]))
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
    read[0] = 0x28;
    let fault = unsupported("the packet", 0x28);
    assert_eq!(Drive::new().send(read), Err(fault));
    let mut short = INQUIRY;
    short[4] = 36;
    let fault = unsupported("the packet", 0x12);
    assert_eq!(Drive::new().send(short), Err(fault));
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
