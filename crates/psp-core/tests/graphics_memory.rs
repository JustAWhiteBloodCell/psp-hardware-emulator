use psp_core::{device::Device, fault::Fault, graphics_memory::GraphicsMemory, memory::Memory};

const DEVICE: &str = "graphics memory control";
const REFRESH: u32 = 0x20;
const TRANSLATION_OFF: u32 = 0x70;
const UNKNOWN_90: u32 = 0x90;

struct Bench(GraphicsMemory, Memory);

impl Bench {
    fn new() -> Self {
        Self(GraphicsMemory::default(), Memory::new([0; 0x1000]))
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.0.write(offset, value, &mut self.1)
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

#[test]
fn the_reset_is_complete_immediately() {
    let mut bench = Bench::new();
    assert_eq!(bench.write(0x10, 1), Ok(()));
    assert_eq!(bench.0.read(0x10), Ok(0));
    assert_eq!(bench.write(0x40, 1), Ok(()));
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut bench = Bench::new();
    for offset in [0x00, 0x30, 0x80, 0xA0] {
        assert_eq!(bench.0.read(offset), Err(unknown_register(offset)));
        assert_eq!(bench.write(offset, 0), Err(unknown_register(offset)));
    }
}

#[test]
fn a_value_that_we_do_not_emulate_is_a_fault() {
    let values = [
        (0x40, 2, "the enable value"),
        (REFRESH, 0x6C5, "the refresh value"),
        (TRANSLATION_OFF, 0, "the address translation value"),
        (UNKNOWN_90, 1, "the value of register 0x90"),
    ];
    for (offset, value, what) in values {
        let fault = Fault::Unsupported {
            device: DEVICE,
            what,
            value,
        };
        assert_eq!(Bench::new().write(offset, value), Err(fault));
    }
}

#[test]
fn a_register_keeps_the_value_of_the_driver() {
    for (offset, value) in [(REFRESH, 0x6C4), (TRANSLATION_OFF, 1)] {
        let mut bench = Bench::new();
        assert_eq!(bench.write(offset, value), Ok(()));
        assert_eq!(bench.0.read(offset), Ok(value));
    }
}

/// We do not know the value at the start.
#[test]
fn a_read_before_the_first_write_is_a_fault() {
    for offset in [REFRESH, TRANSLATION_OFF] {
        assert_eq!(
            Bench::new().0.read(offset),
            Err(unknown_register(offset)),
            "{offset:#x}"
        );
    }
}

#[test]
fn the_driver_only_writes_register_90() {
    let mut bench = Bench::new();
    assert_eq!(bench.write(UNKNOWN_90, 3), Ok(()));
    assert_eq!(bench.0.read(UNKNOWN_90), Err(unknown_register(UNKNOWN_90)));
}
