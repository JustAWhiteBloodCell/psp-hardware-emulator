use psp_core::{
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
    memory_stick::MemoryStick,
};

const DEVICE: &str = "Memory Stick controller";
const STATUS: u32 = 0x04;
const CONTROL: u32 = 0x3C;
const TRANSFER: u32 = 0x00;
const RESULT: u32 = 0x38;
const REQUEST: u32 = 0x40;

fn read(controller: &mut MemoryStick, offset: u32) -> Option<Result<u32, Fault>> {
    controller.read_narrow(offset, Narrow::Bits16)
}

fn write(controller: &mut MemoryStick, offset: u32, value: u32) -> Option<Result<(), Fault>> {
    let mut memory = Memory::new([0; 0x1000]);
    controller.write_narrow(offset, Narrow::Bits16, value, &mut memory)
}

/// See docs/hardware/memory-stick.md#start
#[test]
fn each_reset_is_complete_immediately() {
    let mut controller = MemoryStick::default();
    for (offset, reset) in [(CONTROL, 0x8000), (STATUS, 0x0001)] {
        assert_eq!(write(&mut controller, offset, reset), Some(Ok(())));
        assert_eq!(read(&mut controller, offset), Some(Ok(0)));
    }
}

#[test]
fn the_registers_keep_the_values_of_the_start() {
    let mut controller = MemoryStick::default();
    for (offset, value) in [(CONTROL, 0x2007), (STATUS, 0x025C)] {
        assert_eq!(write(&mut controller, offset, value), Some(Ok(())));
        assert_eq!(read(&mut controller, offset), Some(Ok(value)));
    }
}

#[test]
fn a_reset_removes_the_old_value_of_its_register() {
    let mut controller = MemoryStick::default();
    for (offset, value, reset) in [(CONTROL, 0x2007, 0x8000), (STATUS, 0x025C, 0x0001)] {
        write(&mut controller, offset, value);
        write(&mut controller, offset, value | reset);
        assert_eq!(read(&mut controller, offset), Some(Ok(0)));
    }
}

/// See docs/hardware/memory-stick.md#restart
#[test]
fn a_program_can_stop_the_transfers_when_there_are_none() {
    let mut controller = MemoryStick::default();
    for offset in [TRANSFER, RESULT] {
        assert_eq!(read(&mut controller, offset), Some(Ok(0)));
    }
    let mut memory = Memory::new([0; 0x1000]);
    assert_eq!(controller.write(REQUEST, 0, &mut memory), Ok(()));
}

#[test]
fn a_program_cannot_start_a_transfer() {
    let mut controller = MemoryStick::default();
    let mut memory = Memory::new([0; 0x1000]);
    let fault = Fault::Unsupported {
        device: DEVICE,
        what: "the request for a transfer",
        value: 0x0001_0002,
    };
    let result = controller.write(REQUEST, 0x0001_0002, &mut memory);
    assert_eq!(result, Err(fault));
    for offset in [TRANSFER, RESULT] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(write(&mut controller, offset, 1), Some(Err(fault)));
    }
}

#[test]
fn an_unknown_bit_is_a_fault() {
    let mut controller = MemoryStick::default();
    for (offset, value) in [(CONTROL, 0x4000), (STATUS, 0x1000)] {
        let fault = Fault::Unsupported {
            device: DEVICE,
            what: "the register bits",
            value,
        };
        assert_eq!(write(&mut controller, offset, value), Some(Err(fault)));
        assert_eq!(read(&mut controller, offset), Some(Ok(0)));
    }
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut controller = MemoryStick::default();
    for offset in [0x02, 0x08, 0x20, 0x30] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(read(&mut controller, offset), Some(Err(fault)));
        assert_eq!(write(&mut controller, offset, 0), Some(Err(fault)));
    }
}

#[test]
fn an_access_with_a_different_width_is_a_fault() {
    let mut controller = MemoryStick::default();
    let mut memory = Memory::new([0; 0x1000]);
    assert_eq!(controller.read_narrow(CONTROL, Narrow::Bits8), None);
    assert_eq!(
        controller.write_narrow(CONTROL, Narrow::Bits8, 0, &mut memory),
        None
    );
    assert!(controller.read(CONTROL).is_err());
    assert!(controller.write(CONTROL, 0, &mut memory).is_err());
}
