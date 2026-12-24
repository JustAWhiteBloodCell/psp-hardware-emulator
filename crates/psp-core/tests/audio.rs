use psp_core::{audio::Audio, device::Device, fault::Fault, memory::Memory};

const POWER: u32 = 0x00;
const RUN: u32 = 0x04;
const DMA_REQUEST: u32 = 0x08;
const ACTIVE: u32 = 0x0C;
const INTERRUPT_STATE: u32 = 0x1C;
const INTERRUPT_CLEAR: u32 = 0x20;
const INTERRUPT_ENABLE: u32 = 0x24;
const QUEUE_STATE: u32 = 0x28;
const QUEUE_RESET: u32 = 0x2C;
const RATE_CONVERSION: u32 = 0x40;
const CONVERTED_RATE: u32 = 0x44;
const VOLUME: u32 = 0x50;
const OUTPUT_QUEUE: u32 = 0x60;

const ALL_CHANNELS: u32 = 7;
const OUTPUTS_HAVE_SPACE: u32 = 0x30;

struct Bench(Audio, Memory);

impl Bench {
    fn new() -> Self {
        Self(Audio::default(), Memory::new([0; 0x1000]))
    }

    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.0.read(offset)
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.0.write(offset, value, &mut self.1)
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "audio",
        what,
        value,
    }
}

/// The sequence of audio.prx 1.50. See docs/hardware/audio.md#start-sequence
#[test]
fn the_start_sequence_of_the_driver_is_complete() {
    let mut audio = Bench::new();
    audio.write(POWER, 1).unwrap();
    audio.write(RUN, 0).unwrap();
    assert_eq!(audio.read(ACTIVE), Ok(0));
    audio.write(QUEUE_RESET, ALL_CHANNELS).unwrap();
    assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUTS_HAVE_SPACE));
    audio.write(INTERRUPT_ENABLE, 0).unwrap();
    audio.write(INTERRUPT_CLEAR, ALL_CHANNELS).unwrap();
    audio.write(DMA_REQUEST, ALL_CHANNELS).unwrap();
    audio.write(0x14, 0x1208).unwrap();
    assert_eq!(audio.read(VOLUME), Ok(0));
    audio.write(VOLUME, 0x8000).unwrap();
    audio.write(0x18, 0).unwrap();
    audio.write(0x38, 0x80).unwrap();
    audio.write(RATE_CONVERSION, 1).unwrap();
}

#[test]
fn settings_keep_their_values() {
    let mut audio = Bench::new();
    for (offset, value) in [
        (POWER, 1),
        (DMA_REQUEST, ALL_CHANNELS),
        (0x10, 3),
        (INTERRUPT_ENABLE, ALL_CHANNELS),
        (0x38, 0x100),
        (0x3C, 0x80),
        (CONVERTED_RATE, 0xFFFF),
        (VOLUME, 0xFFFF),
    ] {
        assert_eq!(audio.write(offset, value), Ok(()), "{offset:#x}");
        assert_eq!(audio.read(offset), Ok(value), "{offset:#x}");
    }
}

/// The driver waits until bit 1 is 0 after it writes the rate.
#[test]
fn a_change_of_the_converted_rate_is_complete_immediately() {
    let mut audio = Bench::new();
    audio.write(RATE_CONVERSION, 4).unwrap();
    audio.write(CONVERTED_RATE, 0x100).unwrap();
    assert_eq!(audio.read(RATE_CONVERSION), Ok(4));
}

#[test]
fn an_idle_device_has_no_interrupt() {
    let mut audio = Bench::new();
    audio.write(INTERRUPT_ENABLE, ALL_CHANNELS).unwrap();
    audio.0.advance(1_000_000);
    assert_eq!(audio.read(INTERRUPT_STATE), Ok(0));
    assert_eq!(audio.0.interrupts(), 0);
}

/// We do not play sound yet, so the machine must show that a program needs it.
#[test]
fn the_start_of_a_channel_is_a_fault() {
    let mut audio = Bench::new();
    for channels in 1..=ALL_CHANNELS {
        let fault = unsupported("the start of the channels", channels);
        assert_eq!(audio.write(RUN, channels), Err(fault));
        assert_eq!(audio.read(ACTIVE), Ok(0));
    }
}

#[test]
fn a_sample_is_a_fault() {
    let mut audio = Bench::new();
    for queue in [OUTPUT_QUEUE, 0x70] {
        let fault = unsupported("a sample in the queue at offset", queue);
        assert_eq!(audio.write(queue, 0), Err(fault));
    }
}

#[test]
fn unknown_values_are_faults() {
    let mut audio = Bench::new();
    for (offset, value) in [
        (POWER, 2),
        (DMA_REQUEST, 8),
        (0x10, 8),
        (0x14, 0x1209),
        (0x18, 1),
        (INTERRUPT_CLEAR, 8),
        (INTERRUPT_ENABLE, 8),
        (QUEUE_RESET, 8),
        (0x38, 0x81),
        (RATE_CONVERSION, 2),
        (CONVERTED_RATE, 0x1_0000),
        (VOLUME, 0x1_0000),
    ] {
        let fault = unsupported("the value of a register", value);
        assert_eq!(audio.write(offset, value), Err(fault), "{offset:#x}");
    }
}

#[test]
fn unknown_registers_are_faults() {
    let mut audio = Bench::new();
    for offset in [0x30, 0x48, 0x54, 0x90] {
        let fault = Fault::Register {
            device: "audio",
            offset,
        };
        assert_eq!(audio.read(offset), Err(fault));
        assert_eq!(audio.write(offset, 0), Err(fault));
    }
    for offset in [ACTIVE, INTERRUPT_STATE, QUEUE_STATE] {
        let fault = Fault::Register {
            device: "audio",
            offset,
        };
        assert_eq!(audio.write(offset, 0), Err(fault));
    }
}
