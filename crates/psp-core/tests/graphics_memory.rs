use psp_core::{
    device::Device,
    fault::Fault,
    graphics_memory::GraphicsMemory,
    memory::Memory,
    saved_state::{SectionId, StateFile},
};

const DEVICE: &str = "graphics memory control";
const REFRESH_MODE: u32 = 0x00;
const REFRESH: u32 = 0x20;
const REFRESH_30: u32 = 0x30;
const ENABLE: u32 = 0x40;
const TRANSLATION_OFF: u32 = 0x70;
const TRANSLATION_WIDTH: u32 = 0x80;
const UNKNOWN_90: u32 = 0x90;

struct Bench(GraphicsMemory, Memory);

impl Bench {
    fn new() -> Self {
        let memory = Memory::new([0; 0x1000]);
        Self(GraphicsMemory::new(&memory), memory)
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
    for offset in [0x84, 0xA0] {
        assert_eq!(bench.0.read(offset), Err(unknown_register(offset)));
        assert_eq!(bench.write(offset, 0), Err(unknown_register(offset)));
    }
}

#[test]
fn a_value_that_we_do_not_emulate_is_a_fault() {
    let values = [
        (REFRESH_MODE, 1 << 24, "the refresh mode"),
        (REFRESH_30, 1 << 10, "the value of register 0x30"),
        (ENABLE, 2, "the enable value"),
        (REFRESH, 1 << 22, "the refresh value"),
        (TRANSLATION_OFF, 2, "the address translation value"),
        (TRANSLATION_WIDTH, 0x201, "the address translation width"),
        (TRANSLATION_WIDTH, 0x1000, "the address translation width"),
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
    for (offset, value) in [
        (REFRESH_MODE, 0x00F0_0000),
        (REFRESH, 0x6C4),
        (REFRESH, 0x3F_FFFF),
        (REFRESH_30, 0x3FF),
        (ENABLE, 1),
        (ENABLE, 3),
        (TRANSLATION_OFF, 1),
    ] {
        let mut bench = Bench::new();
        assert_eq!(bench.write(offset, value), Ok(()));
        assert_eq!(bench.0.read(offset), Ok(value));
    }
}

/// We do not know the value at the start.
#[test]
fn a_read_before_the_first_write_is_a_fault() {
    for offset in [REFRESH, REFRESH_30, ENABLE] {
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

#[test]
fn the_address_translation_is_off_at_the_start() {
    let mut bench = Bench::new();
    for (offset, value) in [(TRANSLATION_OFF, 1), (TRANSLATION_WIDTH, 0)] {
        assert_eq!(bench.0.read(offset), Ok(value));
        assert_eq!(bench.write(offset, value), Ok(()));
        assert_eq!(bench.0.read(offset), Ok(value));
    }
    assert_eq!(bench.0.warnings(), []);
}

/// The driver reads the two registers before a sleep, and writes the values after it.
#[test]
fn the_registers_of_the_address_translation_keep_their_value() {
    let mut bench = Bench::new();
    for width in [0x100, 0x200, 0x400, 0x800, 0] {
        assert_eq!(bench.write(TRANSLATION_WIDTH, width), Ok(()));
        assert_eq!(bench.0.read(TRANSLATION_WIDTH), Ok(width));
    }
    for value in [0, 1] {
        assert_eq!(bench.write(TRANSLATION_OFF, value), Ok(()));
        assert_eq!(bench.0.read(TRANSLATION_OFF), Ok(value));
    }
}

#[test]
fn an_address_translation_that_is_on_gives_a_warning() {
    let mut bench = Bench::new();
    bench.write(TRANSLATION_WIDTH, 0x200).unwrap();
    assert_eq!(bench.0.warnings(), [], "the translation is off");
    bench.write(TRANSLATION_OFF, 0).unwrap();
    bench.write(TRANSLATION_WIDTH, 0x200).unwrap();
    let warnings = bench.0.warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!((warnings[0].value, warnings[0].count), (0x200, 2));
    let text = warnings[0].to_string();
    assert!(text.contains("depths"), "{text}");
}

#[test]
fn a_state_without_the_address_translation_has_it_off() {
    let mut old = StateFile::save();
    let id = SectionId {
        name: DEVICE,
        version: 2,
    };
    old.section(id, |section| {
        section.value(&mut 0x0060_0000_u32)?;
        section.value(&mut Some(1_u32))?;
        section.value(&mut Some(2_u32))?;
        section.value(&mut Some(3_u32))
    })
    .unwrap();
    let mut bench = Bench::new();
    bench.write(TRANSLATION_WIDTH, 0x200).unwrap();
    bench.write(TRANSLATION_OFF, 0).unwrap();
    let bytes = old.into_bytes().unwrap();
    let mut file = StateFile::load(&bytes).unwrap();
    bench.0.state(&mut file).unwrap();
    file.end().unwrap();
    let registers = [
        (REFRESH_MODE, 0x0060_0000),
        (REFRESH, 1),
        (REFRESH_30, 2),
        (ENABLE, 3),
        (TRANSLATION_OFF, 1),
        (TRANSLATION_WIDTH, 0),
    ];
    for (offset, value) in registers {
        assert_eq!(bench.0.read(offset), Ok(value), "{offset:#x}");
    }
    assert_eq!(bench.0.warnings(), []);
}

/// The driver reads this register before its first write.
#[test]
fn the_refresh_mode_is_0_at_the_start() {
    assert_eq!(Bench::new().0.read(REFRESH_MODE), Ok(0));
}
