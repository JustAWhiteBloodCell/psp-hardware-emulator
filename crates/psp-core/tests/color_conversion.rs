use psp_core::{color_conversion::ColorConversion, device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "color conversion";
const CONTROL: u32 = 0x10;

fn write(device: &mut ColorConversion, offset: u32, value: u32) -> Result<(), Fault> {
    device.write(offset, value, &mut Memory::new([0; 0x1000]))
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}

#[test]
fn the_matrix_keeps_its_values() {
    let mut device = ColorConversion::default();
    for (offset, value) in [
        (0x00, 0x3FFF_FFFF),
        (0x04, 0x1234_5678),
        (0x08, 1),
        (0x0C, 0x1FF),
    ] {
        assert_eq!(device.read(offset), Ok(0), "{offset:#x}");
        assert_eq!(write(&mut device, offset, value), Ok(()), "{offset:#x}");
        assert_eq!(device.read(offset), Ok(value), "{offset:#x}");
    }
}

#[test]
fn a_bit_after_the_matrix_values_is_a_fault() {
    let mut device = ColorConversion::default();
    for (offset, value) in [(0x00, 1 << 30), (0x08, 1 << 31), (0x0C, 1 << 9)] {
        let fault = unsupported("the matrix value", value);
        assert_eq!(write(&mut device, offset, value), Err(fault));
    }
}

#[test]
fn a_program_can_stop_but_not_start_a_conversion() {
    let mut device = ColorConversion::default();
    assert_eq!(write(&mut device, CONTROL, 0), Ok(()));
    assert_eq!(device.read(CONTROL), Ok(0));
    let fault = unsupported("a conversion with the control value", 1);
    assert_eq!(write(&mut device, CONTROL, 1), Err(fault));
}
