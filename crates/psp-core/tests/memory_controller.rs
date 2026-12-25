use psp_core::{device::Device, fault::Fault, memory::Memory, memory_controller::MemoryController};

const COMMAND: u32 = 0x20;
const PARAMETER: u32 = 0x24;
const REFRESH: u32 = 0x2C;
const SETTINGS: u32 = 0x30;
const CALIBRATION: u32 = 0x40;
const BUSY: u32 = 1 << 16;

struct Chip(MemoryController, Memory);

impl Chip {
    fn new() -> Self {
        Self(MemoryController::default(), Memory::new([0; 0x1000]))
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.0.write(offset, value, &mut self.1)
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "memory controller",
        what,
        value,
    }
}

#[test]
fn the_setting_registers_keep_their_values() {
    let mut chip = Chip::new();
    for (offset, value) in [
        (PARAMETER, 0x400),
        (REFRESH, 0x8000_0004),
        (SETTINGS, 0x1111_0410),
        (0x34, 7),
        (0x38, 0),
        (0x44, 0),
    ] {
        assert_eq!(chip.write(offset, value), Ok(()), "{offset:#x}");
        assert_eq!(chip.0.read(offset), Ok(value), "{offset:#x}");
    }
}

#[test]
fn a_command_is_complete_immediately() {
    let mut chip = Chip::new();
    for command in [0x8025, 0x8022, 0x8020, 0x8002] {
        assert_eq!(chip.write(COMMAND, command), Ok(()));
        assert_eq!(chip.0.read(COMMAND).unwrap() & BUSY, 0);
    }
}

#[test]
fn an_unknown_command_is_a_fault() {
    let fault = Err(unsupported("the command", 0x8024));
    assert_eq!(Chip::new().write(COMMAND, 0x8024), fault);
}

#[test]
fn the_calibration_has_only_the_values_that_we_know() {
    let mut chip = Chip::new();
    for value in [0x1A, 0x18, 0x20, 0x2A, 0x2B] {
        assert_eq!(chip.write(CALIBRATION, value), Ok(()));
        assert_eq!(chip.0.read(CALIBRATION), Ok(value));
    }
    let fault = Err(unsupported("the calibration value", 0x2C));
    assert_eq!(chip.write(CALIBRATION, 0x2C), fault);
}

/// The driver writes a CPU register that it does not set, so each value is possible.
#[test]
fn a_flush_with_any_value_is_complete_immediately() {
    let mut chip = Chip::new();
    for value in [0x04, 0x0005_5F20, u32::MAX] {
        assert_eq!(chip.write(0x04, value), Ok(()), "{value:#x}");
        assert_eq!(chip.0.read(0x04), Ok(0), "{value:#x}");
    }
}

/// `syscon.prx` waits for a bit of this register before a sleep.
#[test]
fn the_controller_is_always_ready_for_a_sleep() {
    let mut chip = Chip::new();
    assert_eq!(chip.0.read(0x00), Ok(0));
    let fault = Fault::Register {
        device: "memory controller",
        offset: 0x00,
    };
    assert_eq!(chip.write(0x00, 0), Err(fault));
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut chip = Chip::new();
    let fault = Fault::Register {
        device: "memory controller",
        offset: 0x08,
    };
    assert_eq!(chip.0.read(0x08), Err(fault));
    assert_eq!(chip.write(0x08, 0), Err(fault));
}
