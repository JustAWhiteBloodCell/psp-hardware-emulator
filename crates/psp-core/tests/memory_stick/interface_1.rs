//! Interface 1, with no WLAN chip. See docs/hardware/memory-stick.md#interface-1

use psp_core::{
    device::Device, fault::Fault, memory::Memory, memory_stick::interface_1::Interface1,
};

const DEVICE: &str = "Memory Stick interface 1";
const CONTROL: u32 = 0x3C;
const DMA_REQUEST: u32 = 0x40;

fn write(interface: &mut Interface1, offset: u32, value: u32) -> Result<(), Fault> {
    interface.write(offset, value, &mut Memory::new([0; 0x1000]))
}

/// The driver reads each register and adds its bits.
#[test]
fn the_registers_keep_the_bits_of_the_driver() {
    let mut interface = Interface1::default();
    for (offset, bits) in [
        (CONTROL, 0x2020),
        (DMA_REQUEST, 0x0001_0000),
        (DMA_REQUEST, 0x20),
        (DMA_REQUEST, 0x400),
    ] {
        let value = interface.read(offset).unwrap() | bits;
        assert_eq!(write(&mut interface, offset, value), Ok(()));
    }
    assert_eq!(interface.read(CONTROL), Ok(0x2020));
    assert_eq!(interface.read(DMA_REQUEST), Ok(0x0001_0420));
}

#[test]
fn unknown_bits_and_registers_are_faults() {
    let mut interface = Interface1::default();
    for (offset, value) in [(CONTROL, 0x4000), (DMA_REQUEST, 0x40)] {
        let fault = Fault::Unsupported {
            device: DEVICE,
            what: "the register value",
            value,
        };
        assert_eq!(write(&mut interface, offset, value), Err(fault));
    }
    for offset in [0x00, 0x30, 0x38] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(interface.read(offset), Err(fault));
        assert_eq!(write(&mut interface, offset, 0), Err(fault));
    }
}
