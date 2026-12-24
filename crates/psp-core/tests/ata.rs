use psp_core::{
    ata::{Ata, AtaDrive},
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
};

const DEVICE: &str = "ATA controller";
/// The writes of the driver at the start. See docs/hardware/umd.md#ata-controller
const START: [(u32, u32); 6] = [
    (0x44, 0xFECC_0000),
    (0x10, 1),
    (0x14, 0x0105_0A01),
    (0x34, 0),
    (0x1C, 0x0002_0A0C),
    (0x04, 0x0402_8002),
];

fn write(ata: &mut Ata, offset: u32, value: u32) -> Result<(), Fault> {
    ata.write(offset, value, &mut Memory::new([0; 0x1000]))
}

#[test]
fn the_controller_accepts_the_start_of_the_driver() {
    let mut ata = Ata::default();
    for (offset, value) in START {
        assert_eq!(ata.read(offset), Ok(0));
        write(&mut ata, offset, value).unwrap();
        assert_eq!(ata.read(offset), Ok(value));
    }
}

#[test]
fn a_different_value_is_a_fault() {
    let mut ata = Ata::default();
    for (offset, value) in START {
        assert_eq!(
            write(&mut ata, offset, value ^ 2),
            Err(Fault::Unsupported {
                device: DEVICE,
                what: "the register value",
                value: value ^ 2,
            })
        );
    }
}

#[test]
fn the_controller_shows_its_identity() {
    let mut ata = Ata::default();
    assert_eq!(ata.read(0), Ok(0x0001_0033));
    let fault = Fault::Register {
        device: DEVICE,
        offset: 0,
    };
    assert_eq!(write(&mut ata, 0, 0x0001_0033), Err(fault));
}

/// See docs/hardware/umd.md#ata-drive
#[test]
fn the_drive_is_not_busy() {
    let mut drive = AtaDrive;
    for status in [0x07, 0x0E] {
        assert_eq!(drive.read_narrow(status, Narrow::Bits8), Some(Ok(0)));
    }
}

#[test]
fn the_drive_shows_the_atapi_signature() {
    let mut drive = AtaDrive;
    for (offset, value) in [(2, 1), (3, 1), (4, 0x14), (5, 0xEB), (6, 0)] {
        assert_eq!(drive.read_narrow(offset, Narrow::Bits8), Some(Ok(value)));
    }
}

#[test]
fn all_other_accesses_to_the_drive_are_faults() {
    let mut drive = AtaDrive;
    let mut memory = Memory::new([0; 0x1000]);
    let fault = |offset| Fault::Register {
        device: "ATA drive",
        offset,
    };
    for offset in [0x00, 0x01, 0x08] {
        let read = drive.read_narrow(offset, Narrow::Bits8);
        assert_eq!(read, Some(Err(fault(offset))));
    }
    let write = drive.write_narrow(0x0E, Narrow::Bits8, 4, &mut memory);
    assert_eq!(write, Some(Err(fault(0x0E))));
    assert_eq!(drive.read_narrow(0x0E, Narrow::Bits16), None);
    assert_eq!(drive.read(0x0C), Err(fault(0x0C)));
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut ata = Ata::default();
    for offset in [0x08, 0x40, 0x4C] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(ata.read(offset), Err(fault));
        assert_eq!(write(&mut ata, offset, 0), Err(fault));
    }
}
