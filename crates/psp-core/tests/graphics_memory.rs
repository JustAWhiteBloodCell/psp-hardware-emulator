use psp_core::{device::Device, fault::Fault, graphics_memory::GraphicsMemory, memory::Memory};

const DEVICE: &str = "graphics memory control";

#[test]
fn the_reset_is_complete_immediately() {
    let mut memory = Memory::new([0; 0x1000]);
    assert_eq!(GraphicsMemory.write(0x10, 1, &mut memory), Ok(()));
    assert_eq!(GraphicsMemory.read(0x10), Ok(0));
    assert_eq!(GraphicsMemory.write(0x40, 1, &mut memory), Ok(()));
}

#[test]
fn unknown_registers_and_values_are_faults() {
    let mut memory = Memory::new([0; 0x1000]);
    let offset = 0x20;
    let unknown = Fault::Register {
        device: DEVICE,
        offset,
    };
    assert_eq!(GraphicsMemory.read(offset), Err(unknown));
    assert_eq!(GraphicsMemory.write(offset, 0, &mut memory), Err(unknown));
    let fault = Fault::Unsupported {
        device: DEVICE,
        what: "the enable value",
        value: 2,
    };
    assert_eq!(GraphicsMemory.write(0x40, 2, &mut memory), Err(fault));
}
