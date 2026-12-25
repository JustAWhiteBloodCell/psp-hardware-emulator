use psp_core::{ata::Ata, device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "ATA controller";
/// The writes of the driver at the start, and before data for the controller. See docs/hardware/umd.md#ata-controller
const WRITES: [(u32, u32); 8] = [
    (0x44, 0xFECC_0000),
    (0x10, 1),
    (0x14, 0x0105_0A01),
    (0x34, 0),
    (0x1C, 0x0002_0A0C),
    (0x04, 0x0402_8002),
    (0x38, 0x0001_0100),
    (0x40, 1),
];

fn write(ata: &mut Ata, offset: u32, value: u32) -> Result<(), Fault> {
    ata.write(offset, value, &mut Memory::new([0; 0x1000]))
}

#[test]
fn the_controller_keeps_the_values_of_the_driver() {
    let mut ata = Ata::default();
    for (offset, value) in WRITES {
        assert_eq!(ata.read(offset), Ok(0));
        write(&mut ata, offset, value).unwrap();
        assert_eq!(ata.read(offset), Ok(value));
    }
}

#[test]
fn a_different_value_is_a_fault() {
    let mut ata = Ata::default();
    for (offset, value) in WRITES {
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

/// The driver stops the controller before a sleep.
#[test]
fn the_driver_can_stop_and_start_the_controller() {
    let mut ata = Ata::default();
    for value in [1, 0, 1] {
        assert_eq!(write(&mut ata, 0x10, value), Ok(()));
        assert_eq!(ata.read(0x10), Ok(value));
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

#[test]
fn an_unknown_register_is_a_fault() {
    let mut ata = Ata::default();
    for offset in [0x08, 0x3C, 0x4C] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(ata.read(offset), Err(fault));
        assert_eq!(write(&mut ata, offset, 0), Err(fault));
    }
}
