use psp_core::{device::Device, dma_idle::IdleChannel, fault::Fault, memory::Memory};

const DEVICE: &str = "DMA channel 3";
const CONFIGURATION: u32 = 0x10;

fn write(offset: u32, value: u32) -> Result<(), Fault> {
    IdleChannel(DEVICE).write(offset, value, &mut Memory::new([0; 0x1000]))
}

#[test]
fn a_program_can_stop_the_channel() {
    assert_eq!(write(CONFIGURATION, 0), Ok(()));
    assert_eq!(IdleChannel(DEVICE).read(CONFIGURATION), Ok(0));
}

#[test]
fn a_start_is_a_fault() {
    let fault = Fault::Unsupported {
        device: DEVICE,
        what: "the configuration",
        value: 0xC001,
    };
    assert_eq!(write(CONFIGURATION, 0xC001), Err(fault));
}

#[test]
fn each_other_register_is_a_fault() {
    for offset in [0, 4, 8, 12] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(write(offset, 0), Err(fault));
        assert_eq!(IdleChannel(DEVICE).read(offset), Err(fault));
    }
}
