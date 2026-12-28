use crate::device::{check, load, save, write};
use psp_core::{
    ata::Ata,
    clock_generator::ClockGenerator,
    device::Device,
    fault::Fault,
    gpio::Gpio,
    graphics_memory::GraphicsMemory,
    i2c::I2c,
    memory::Memory,
    memory_controller::MemoryController,
    memory_protection::MemoryProtection,
    processor::Processor,
    saved_state::{SectionId, StateError, StateFile},
    uart::Uart,
};

#[test]
fn the_pins_keep_their_signals() {
    let mut gpio = Gpio::new(1 << 4);
    let writes = [
        (0x00, 0x0F00),
        (0x08, 0x0300),
        (0x14, 1 << 5),
        (0x18, 1 << 6),
        (0x1C, 1 << 6),
        (0x30, 0x0102_0304),
        (0x40, 7 << 4),
    ];
    write(&mut gpio, &writes);
    gpio.set_inputs(1 << 6);
    assert_ne!(gpio.interrupts(), 0);
    let new = || Gpio::new(1 << 4);
    let bytes = save(&mut gpio);
    let mut loaded = load(new(), &bytes).unwrap();
    // An edge shows the old signal and the pins that watch it.
    for pins in [&mut gpio, &mut loaded] {
        pins.set_inputs(1 << 5);
        pins.set_inputs(0);
    }
    assert_eq!(loaded.read(0x20), gpio.read(0x20));
    check(0x4C, new, gpio);
}

const DATA: u32 = 0x0C;

fn i2c() -> I2c {
    I2c::new(ClockGenerator::new([1, 2, 3]))
}

fn three_bytes(port: &mut I2c) -> [Result<u32, Fault>; 3] {
    [(); 3].map(|()| port.read(DATA))
}

/// The CPU read one byte of an answer, and it already wrote the first byte of a new message.
#[test]
fn a_transfer_of_the_i2c_port_continues() {
    let mut port = i2c();
    let change = [
        (DATA, 0xD2),
        (DATA, 0x82),
        (DATA, 0x44),
        (0x08, 2),
        (0x04, 0x87),
    ];
    let read = [
        (DATA, 0xD3),
        (0x08, 0),
        (0x04, 0x85),
        (0x08, 3),
        (0x04, 0x8A),
    ];
    let settings = [(0x10, 5), (0x14, 6), (0x1C, 1), (0x2C, 1), (DATA, 0xD3)];
    write(&mut port, &[&change[..], &read, &settings].concat());
    assert_eq!(port.read(DATA), Ok(3), "the number of registers");
    let mut loaded = load(i2c(), &save(&mut port)).unwrap();
    // The message is complete, and the port reads the clock generator again.
    let again = [(0x08, 0), (0x04, 0x85), (0x08, 3), (0x04, 0x8A)];
    for port in [&mut port, &mut loaded] {
        assert_eq!(three_bytes(port), [Ok(1), Ok(2), Ok(0x44)]);
        write(port, &again);
        assert_eq!(port.read(DATA), Ok(3));
        assert_eq!(three_bytes(port), [Ok(1), Ok(2), Ok(0x44)]);
    }
    check(0x30, i2c, port);
}

/// The answer to a read needs the address byte of an earlier message.
#[test]
fn the_i2c_port_keeps_the_chip_address() {
    let mut port = i2c();
    write(&mut port, &[(DATA, 0xD3), (0x04, 0x85)]);
    let mut loaded = load(i2c(), &save(&mut port)).unwrap();
    write(&mut loaded, &[(0x04, 0x8A)]);
}

#[test]
fn the_clock_generator_keeps_the_selected_register() {
    let mut port = i2c();
    let select = [(DATA, 0xD2), (DATA, 0x82), (0x08, 1), (0x04, 0x85)];
    write(&mut port, &select);
    let mut loaded = load(i2c(), &save(&mut port)).unwrap();
    let read = [(DATA, 0xD3), (0x08, 0), (0x04, 0x85), (0x04, 0x8A)];
    write(&mut loaded, &read);
    assert_eq!(loaded.read(DATA), Ok(3));
}

#[test]
fn a_uart_keeps_the_text_that_nobody_took() {
    let new = || Uart::new("test UART");
    let mut uart = new();
    let settings = [(0x24, 1), (0x28, 2), (0x2C, 3), (0x30, 0x301), (0x34, 4)];
    write(&mut uart, &settings);
    write(&mut uart, &[(0x38, 1 << 4), (0, 0x48), (0, 0x69)]);
    let mut loaded = load(new(), &save(&mut uart)).unwrap();
    assert_eq!(loaded.take_output(), b"Hi");
    check(0x4C, new, uart);
}

#[test]
fn the_two_uarts_have_different_names() {
    let bytes = save(&mut Uart::new("first"));
    let error = load(Uart::new("second"), &bytes).err();
    assert_eq!(error, Some(StateError::Absent("second".to_owned())));
}

#[test]
fn the_memory_controllers_keep_their_settings() {
    let mut controller = MemoryController::default();
    let settings = [(0x20, 0x8020), (0x40, 0x18)];
    write(&mut controller, &settings);
    for offset in [0x24, 0x2C, 0x30, 0x34, 0x38, 0x44] {
        write(&mut controller, &[(offset, offset + 1)]);
    }
    check(0x48, MemoryController::default, controller);

    let new = || GraphicsMemory::new(&Memory::new([0; 0x1000]));
    let mut graphics = new();
    let settings = [
        (0x00, 0x0070_0000),
        (0x20, 5),
        (0x30, 6),
        (0x40, 3),
        (0x80, 0x200),
        (0x70, 0),
    ];
    write(&mut graphics, &settings);
    check(0x94, new, graphics);
    check(0x94, new, new());
}

#[test]
fn the_memory_protection_keeps_its_registers() {
    for processor in [Processor::Main, Processor::MediaEngine] {
        let new = || MemoryProtection::new(processor);
        let mut protection = new();
        let common = [
            (0x00, 1),
            (0x04, 2),
            (0x08, 3),
            (0x0C, 4),
            (0x3C, 5),
            (0x44, 0x60),
            (0x48, 3),
        ];
        write(&mut protection, &common);
        check(0x48, new, protection);
    }
}

/// Version 2 had no warnings.
#[test]
fn an_old_state_of_the_memory_protection_has_no_warning() {
    let version_2 = SectionId {
        name: "memory protection",
        version: 2,
    };
    let mut file = StateFile::save();
    file.section(version_2, |section| section.value(&mut [7u32; 21]))
        .unwrap();
    let mut loaded = load(MemoryProtection::default(), &file.into_bytes().unwrap()).unwrap();
    assert_eq!(loaded.read(0x0C), Ok(7));
    assert_eq!(loaded.warnings(), []);
}

#[test]
fn the_ata_controller_keeps_its_registers() {
    let mut ata = Ata::default();
    write(&mut ata, &[(0x04, 0x0402_8002), (0x44, 0xFECC_0000)]);
    check(0x48, Ata::default, ata);
}
