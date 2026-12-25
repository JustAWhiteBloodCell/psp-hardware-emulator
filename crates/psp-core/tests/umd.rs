use psp_core::{
    address::PhysAddr,
    ata_drive::AtaDrive,
    device::{Device, Narrow},
    disc::{Disc, Region, SECTOR_SIZE, SectorError},
    fault::Fault,
    memory::Memory,
    umd::Umd,
    warning::Warning,
};
use std::{cell::RefCell, rc::Rc};

const RESET: u32 = 0x08;
const COMMAND: u32 = 0x10;
const CANCEL: u32 = 0x14;
const MODE: u32 = 0x18;
const STATE: u32 = 0x1C;
const INTERRUPTS: u32 = 0x20;
const CLEAR: u32 = 0x24;
const ENABLE: u32 = 0x28;
const DISABLE: u32 = 0x2C;
const ERROR: u32 = 0x30;
const SETTING: u32 = 0x38;

const DRIVER_INTERRUPTS: u32 = 0xF_00F3;
const LINE: u64 = 1 << 6;

const SIZE: u32 = 0x90;
const CONNECT: u32 = 0x94;

/// A controller and a drive with no disc.
fn new_umd() -> Umd {
    Umd::new(Rc::default())
}

fn write(umd: &mut Umd, offset: u32, value: u32) -> Result<(), Fault> {
    umd.write(offset, value, &mut Memory::new([0; 0x1000]))
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "UMD controller",
        what,
        value,
    }
}

/// See docs/hardware/umd.md#start
#[test]
fn the_controller_starts_with_no_error_and_no_command() {
    let mut umd = new_umd();
    for offset in [
        RESET, CANCEL, MODE, STATE, INTERRUPTS, ENABLE, ERROR, SETTING,
    ] {
        assert_eq!(umd.read(offset), Ok(0));
    }
    assert_eq!(umd.interrupts(), 0);
}

#[test]
fn the_driver_can_set_up_the_controller() {
    let mut umd = new_umd();
    for (offset, value) in [(RESET, 1), (SETTING, 4)] {
        write(&mut umd, offset, value).unwrap();
        assert_eq!(umd.read(offset), Ok(value));
    }
    for offset in (0x40..0x90).step_by(4) {
        write(&mut umd, offset, 0x0810_0000 + offset).unwrap();
        assert_eq!(umd.read(offset), Ok(0x0810_0000 + offset));
    }
}

#[test]
fn each_interrupt_has_a_bit_to_enable_and_a_bit_to_disable_it() {
    let mut umd = new_umd();
    write(&mut umd, ENABLE, 0xF_0003).unwrap();
    write(&mut umd, ENABLE, 0xF0).unwrap();
    assert_eq!(umd.read(ENABLE), Ok(DRIVER_INTERRUPTS));
    assert_eq!(umd.read(DISABLE), Ok(0));
    write(&mut umd, DISABLE, 1).unwrap();
    assert_eq!(umd.read(ENABLE), Ok(0xF_00F2));
}

/// The driver waits for this interrupt with no time limit.
#[test]
fn a_command_ends_with_an_interrupt() {
    for command in [0x101, 0x102, 0x103, 0x104, 0x105, 0x109] {
        let mut umd = new_umd();
        write(&mut umd, ENABLE, DRIVER_INTERRUPTS).unwrap();
        write(&mut umd, COMMAND, command).unwrap();
        assert_eq!(umd.interrupts(), LINE);
        assert_eq!(umd.read(INTERRUPTS), Ok(1));
        assert_eq!(umd.read(ERROR), Ok(0));
        write(&mut umd, DISABLE, 1).unwrap();
        assert_eq!(umd.interrupts(), 0);
        assert_eq!(umd.read(CLEAR), Ok(0));
        write(&mut umd, CLEAR, 1).unwrap();
        assert_eq!(umd.read(INTERRUPTS), Ok(0));
        write(&mut umd, ENABLE, 1).unwrap();
        assert_eq!(umd.interrupts(), 0);
    }
}

#[test]
fn command_11_ends_with_no_interrupt() {
    let mut umd = new_umd();
    write(&mut umd, ENABLE, DRIVER_INTERRUPTS).unwrap();
    write(&mut umd, COMMAND, 0x10B).unwrap();
    assert_eq!(umd.interrupts(), 0);
    assert_eq!(umd.read(INTERRUPTS), Ok(0));
}

#[test]
fn each_command_with_no_known_work_gives_a_warning() {
    let mut umd = new_umd();
    assert_eq!(umd.warnings(), []);
    let commands = [0x10B, 0x101, 0x102, 0x103, 0x104, 0x105, 0x109];
    for command in commands {
        write(&mut umd, COMMAND, command).unwrap();
    }
    let expected = commands.map(|value| Warning {
        device: "UMD controller",
        what: "did no work for command".into(),
        value,
        count: 1,
    });
    assert_eq!(umd.warnings(), expected);
}

#[test]
fn all_other_commands_are_faults() {
    let mut umd = new_umd();
    for command in [0, 1, 0x100, 0x106, 0x107, 0x10C, 0x201] {
        assert_eq!(
            write(&mut umd, COMMAND, command),
            Err(unsupported("the command", command))
        );
    }
}

#[test]
fn an_unknown_bit_is_a_fault() {
    let mut umd = new_umd();
    for (offset, value) in [
        (RESET, 2),
        (SETTING, 1),
        (CLEAR, 4),
        (ENABLE, 0x100),
        (DISABLE, 8),
        (CONNECT, 2),
    ] {
        assert_eq!(
            write(&mut umd, offset, value),
            Err(unsupported("the register value", value))
        );
    }
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut umd = new_umd();
    let fault = |offset| Fault::Register {
        device: "UMD controller",
        offset,
    };
    for offset in [0x00, 0x04, 0x34, 0x3C, 0x98] {
        assert_eq!(umd.read(offset), Err(fault(offset)));
        assert_eq!(write(&mut umd, offset, 0), Err(fault(offset)));
    }
    for offset in [CANCEL, MODE, STATE, INTERRUPTS, ERROR] {
        assert_eq!(write(&mut umd, offset, 0), Err(fault(offset)));
    }
}

const DATA_SIZE: usize = 0x4000;
const TRANSFER_SIZE: u32 = 8 * 2064;
const FIRST: PhysAddr = PhysAddr(0x0810_0000);
const SECOND: PhysAddr = PhysAddr(0x0820_0000);

/// An invented disc with two regions.
struct TestDisc;

impl Disc for TestDisc {
    fn sector_count(&self) -> u32 {
        8
    }

    fn read_sector(
        &mut self,
        number: u32,
        bytes: &mut [u8; SECTOR_SIZE],
    ) -> Result<(), SectorError> {
        bytes.fill(number as u8);
        Ok(())
    }

    fn regions(&self) -> Vec<Region> {
        vec![
            Region {
                code: 0x1234_5678,
                flags: 0x8000_0000,
            },
            Region { code: 1, flags: 2 },
        ]
    }
}

/// The packets as values of the data register.
const DISC_CHECK: [u32; 6] = [0x01F1, 0x0010, 0, 0x0800, 0, 0];
/// Three sectors from sector 5.
const READ: [u32; 6] = [0x0028, 0, 0x0500, 0, 0xE003, 0];

struct Check {
    umd: Umd,
    drive: Rc<RefCell<AtaDrive>>,
    memory: Memory,
}

impl Check {
    /// The driver asked the drive for the disc check. These bytes were in the memory before.
    fn new() -> Self {
        let drive = Rc::new(RefCell::new(AtaDrive::default()));
        drive.borrow_mut().insert(Box::new(TestDisc));
        drive.borrow_mut().set_disc_power(true);
        let mut memory = Memory::new([0; 0x1000]);
        for at in [FIRST, SECOND] {
            memory.slice_mut(at, DATA_SIZE + 1).unwrap().fill(0xEE);
        }
        let mut check = Self {
            umd: Umd::new(drive.clone()),
            drive,
            memory,
        };
        check.send_packet(DISC_CHECK);
        check
    }

    fn send_packet(&mut self, packet: [u32; 6]) {
        let mut write = |offset, width, value| {
            let mut drive = self.drive.borrow_mut();
            drive
                .write_narrow(offset, width, value, &mut self.memory)
                .unwrap()
                .unwrap();
        };
        write(0x01, Narrow::Bits8, 1);
        write(0x07, Narrow::Bits8, 0xA0);
        for value in packet {
            write(0x00, Narrow::Bits16, value);
        }
    }

    /// The driver asked the drive for three sectors.
    fn with_read() -> Self {
        let mut check = Self::new();
        check.drive.borrow_mut().send_disc_check().unwrap();
        check.send_packet(READ);
        check
    }

    fn run(&mut self, size: u32, buffers: &[(PhysAddr, usize)]) -> Result<(), Fault> {
        self.run_command(0x108, size, buffers)
    }

    fn run_command(
        &mut self,
        command: u32,
        size: u32,
        buffers: &[(PhysAddr, usize)],
    ) -> Result<(), Fault> {
        let mut writes = vec![(CONNECT, 1), (SIZE, size)];
        for (index, (at, length)) in (0..).zip(buffers) {
            writes.push((0x40 + 8 * index, at.0));
            writes.push((0x44 + 8 * index, *length as u32));
        }
        writes.push((COMMAND, command));
        writes
            .into_iter()
            .try_for_each(|(offset, value)| self.umd.write(offset, value, &mut self.memory))
    }

    fn bytes(&self, at: PhysAddr, size: usize) -> &[u8] {
        self.memory.slice(at, size).unwrap()
    }
}

/// See docs/hardware/umd.md#authentication
fn expected_data() -> Vec<u8> {
    let mut data = vec![0; DATA_SIZE];
    data[0x0C] = 2;
    data[0x28..0x30].copy_from_slice(&[0x78, 0x56, 0x34, 0x12, 0, 0, 0, 0x80]);
    data[0x40..0x48].copy_from_slice(&[1, 0, 0, 0, 2, 0, 0, 0]);
    data
}

#[test]
fn command_8_writes_the_regions_of_the_disc() {
    let mut check = Check::new();
    check.run(TRANSFER_SIZE, &[(FIRST, DATA_SIZE)]).unwrap();
    assert_eq!(check.umd.read(INTERRUPTS), Ok(1));
    assert_eq!(check.umd.read(ERROR), Ok(0));
    let bytes = check.bytes(FIRST, DATA_SIZE + 1);
    assert!(bytes[..DATA_SIZE] == expected_data());
    assert_eq!(bytes[DATA_SIZE], 0xEE);
    let warnings = check.umd.warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].what, "invented the data of command");
    assert_eq!(warnings[0].value, 0x108);
}

#[test]
fn the_data_can_go_to_more_than_one_buffer() {
    let mut check = Check::new();
    let buffers = [(SECOND, 0x2C), (FIRST, DATA_SIZE - 0x2C)];
    check.run(TRANSFER_SIZE, &buffers).unwrap();
    let data = expected_data();
    assert_eq!(check.bytes(SECOND, 0x2D)[..0x2C], data[..0x2C]);
    assert_eq!(check.bytes(SECOND, 0x2D)[0x2C], 0xEE);
    assert!(check.bytes(FIRST, DATA_SIZE - 0x2C) == &data[0x2C..]);
}

#[test]
fn command_8_ends_the_packet_of_the_drive() {
    let mut check = Check::new();
    let buffers = [(FIRST, DATA_SIZE)];
    let status = |check: &Check| {
        let mut drive = check.drive.borrow_mut();
        drive.read_narrow(0x07, Narrow::Bits8).unwrap().unwrap()
    };
    assert_eq!(status(&check), 0x48);
    check.run(TRANSFER_SIZE, &buffers).unwrap();
    assert_eq!(status(&check), 0x40);
    let fault = unsupported("the command without data from the drive", 0x108);
    assert_eq!(check.run(TRANSFER_SIZE, &buffers), Err(fault));
}

#[test]
fn command_8_has_only_one_size() {
    let fault = unsupported("the size of the data", TRANSFER_SIZE - 1);
    let result = Check::new().run(TRANSFER_SIZE - 1, &[(FIRST, DATA_SIZE)]);
    assert_eq!(result, Err(fault));
    for size in [0, DATA_SIZE - 4, DATA_SIZE + 4] {
        let fault = unsupported("the size of the buffers", size as u32);
        let result = Check::new().run(TRANSFER_SIZE, &[(FIRST, size)]);
        assert_eq!(result, Err(fault));
    }
}

#[test]
fn command_8_can_not_write_outside_the_memory() {
    let outside = PhysAddr(0x1000_0000);
    let result = Check::new().run(TRANSFER_SIZE, &[(outside, DATA_SIZE)]);
    assert_eq!(result, Err(Fault::Unmapped(outside)));
}

/// See docs/hardware/umd.md#sectors
#[test]
fn command_10_writes_the_sectors_to_the_buffers() {
    let mut check = Check::with_read();
    let buffers = [(SECOND, 0x804), (FIRST, 3 * SECTOR_SIZE - 0x804)];
    check.run_command(0x10A, 3 * 2064, &buffers).unwrap();
    let mut expected = vec![5; SECTOR_SIZE];
    expected.resize(2 * SECTOR_SIZE, 6);
    expected.resize(3 * SECTOR_SIZE, 7);
    assert!(check.bytes(SECOND, 0x804) == &expected[..0x804]);
    assert!(check.bytes(FIRST, 3 * SECTOR_SIZE - 0x804) == &expected[0x804..]);
    assert_eq!(check.umd.read(INTERRUPTS), Ok(1));
    assert_eq!(check.umd.read(ERROR), Ok(0));
    assert_eq!(check.umd.warnings(), []);
}

/// The file system of 2.50 needs this. See docs/hardware/umd.md#sectors
#[test]
fn the_controller_ignores_two_bits_of_an_address() {
    for extra in 1..4 {
        let mut check = Check::with_read();
        let buffers = [(PhysAddr(FIRST.0 + 8 + extra), 3 * SECTOR_SIZE)];
        check.run_command(0x10A, 3 * 2064, &buffers).unwrap();
        assert_eq!(check.bytes(FIRST, 9), [[0xEE; 8].as_slice(), &[5]].concat());
        let end = PhysAddr(FIRST.0 + 7 + 3 * SECTOR_SIZE as u32);
        assert_eq!(check.bytes(end, 2), [7, 0xEE]);
    }
}

#[test]
fn command_10_needs_the_data_and_the_size_of_a_read() {
    let buffers = [(FIRST, 3 * SECTOR_SIZE)];
    let fault = unsupported("the command without data from the drive", 0x10A);
    let result = Check::new().run_command(0x10A, 3 * 2064, &buffers);
    assert_eq!(result, Err(fault));
    let fault = unsupported("the size of the data", 2 * 2064);
    let result = Check::with_read().run_command(0x10A, 2 * 2064, &buffers);
    assert_eq!(result, Err(fault));
}
