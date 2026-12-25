use psp_core::{
    address::PhysAddr,
    device::Device,
    dma_controller::{DmaController, Transfer},
    fault::Fault,
    memory::Memory,
};

const DEVICE: &str = "DMA controller";
const ENDED: u32 = 0x04;
const CLEAR_ENDED: u32 = 0x08;
const ENDED_WITHOUT_MASK: u32 = 0x14;
const ENABLED_CHANNELS: u32 = 0x1C;
const CONFIGURATION: u32 = 0x30;

const NEXT: u32 = 0x08;
const CONTROL: u32 = 0x0C;
const CHANNEL_CONFIGURATION: u32 = 0x10;

const RAM: u32 = 0x0800_0000;
const QUEUE: u32 = 0x1E00_0060;
/// Words, with bursts of 4. Only the address of the source increases.
const CONTROL_VALUE: u32 = 0x0448_9000;
const INTERRUPT: u32 = 1 << 31;
/// The value of audio.prx 1.50 for output 0.
const START: u32 = 0x0100_C941;
const HALT: u32 = 1 << 18;
const AUDIO_OUTPUT: u32 = 1 << 5;

struct Bench(DmaController, Memory);

impl Bench {
    /// The controller is on, and the memory contains the numbers of its words.
    fn new() -> Self {
        let mut memory = Memory::new([0; 0x1000]);
        for index in 0..64_u32 {
            let at = PhysAddr(RAM + 4 * index);
            memory.write(at, index.to_le_bytes()).unwrap();
        }
        let mut bench = Self(DmaController::default(), memory);
        bench.write(CONFIGURATION, 1).unwrap();
        bench
    }

    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.0.read(offset)
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.0.write(offset, value, &mut self.1)
    }

    fn start(&mut self, channel: u32, next: u32, control: u32) -> Result<(), Fault> {
        self.write(register(channel, 0), RAM)?;
        self.write(register(channel, 4), QUEUE)?;
        self.write(register(channel, NEXT), next)?;
        self.write(register(channel, CONTROL), control)?;
        self.write(register(channel, CHANNEL_CONFIGURATION), START)
    }

    fn descriptor(&mut self, at: u32, words: [u32; 4]) {
        for (index, word) in (0..).zip(words) {
            let at = PhysAddr(at + 4 * index);
            self.1.write(at, word.to_le_bytes()).unwrap();
        }
    }

    fn next(&mut self) -> Result<Option<Transfer>, Fault> {
        self.0.next(AUDIO_OUTPUT, &self.1)
    }

    /// All words until the channel has no more.
    fn all(&mut self) -> Vec<u32> {
        std::iter::from_fn(|| self.next().unwrap())
            .map(|transfer| transfer.value)
            .collect()
    }
}

fn register(channel: u32, offset: u32) -> u32 {
    0x100 + 0x20 * channel + offset
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}

#[test]
fn a_channel_sends_words_to_the_device() {
    let mut dma = Bench::new();
    dma.start(0, 0, CONTROL_VALUE | 3).unwrap();
    for value in 0..3 {
        let transfer = Transfer {
            destination: QUEUE,
            value,
        };
        assert_eq!(dma.read(ENABLED_CHANNELS), Ok(1));
        assert_eq!(dma.next(), Ok(Some(transfer)));
    }
    assert_eq!(dma.next(), Ok(None));
    assert_eq!(dma.read(ENABLED_CHANNELS), Ok(0));
    assert_eq!(dma.read(register(0, 0)), Ok(RAM + 12));
    assert_eq!(dma.read(register(0, 4)), Ok(QUEUE));
    assert_eq!(dma.read(register(0, CONTROL)), Ok(CONTROL_VALUE));
    let stopped = START & !1;
    assert_eq!(dma.read(register(0, CHANNEL_CONFIGURATION)), Ok(stopped));
}

#[test]
fn a_channel_waits_for_the_request_of_its_device() {
    let mut dma = Bench::new();
    dma.start(0, 0, CONTROL_VALUE | 3).unwrap();
    assert_eq!(dma.0.next(!AUDIO_OUTPUT, &dma.1), Ok(None));
    assert_eq!(dma.all(), [0, 1, 2]);
}

#[test]
fn a_channel_follows_its_list() {
    let mut dma = Bench::new();
    let list = RAM + 0x1000;
    dma.descriptor(list, [RAM + 40, QUEUE, 0, INTERRUPT | CONTROL_VALUE | 2]);
    dma.start(7, list, CONTROL_VALUE | 1).unwrap();
    assert_eq!(dma.next().unwrap().unwrap().value, 0);
    // The end of the first part has no interrupt.
    assert_eq!(dma.read(ENDED), Ok(0));
    assert_eq!(dma.read(register(7, NEXT)), Ok(0));
    assert_eq!(dma.all(), [10, 11]);
    assert_eq!(dma.read(ENDED), Ok(1 << 7));
}

#[test]
fn the_end_gives_an_interrupt_until_a_program_clears_it() {
    let mut dma = Bench::new();
    dma.start(1, 0, INTERRUPT | CONTROL_VALUE | 1).unwrap();
    assert_eq!(dma.0.interrupts(), 0);
    dma.all();
    assert_eq!(dma.0.interrupts(), 1 << 22);
    assert_eq!(dma.read(0x00), Ok(2));
    dma.write(CLEAR_ENDED, 0xFD).unwrap();
    assert_eq!(dma.read(ENDED), Ok(2));
    dma.write(CLEAR_ENDED, 2).unwrap();
    assert_eq!(dma.read(ENDED), Ok(0));
    assert_eq!(dma.0.interrupts(), 0);
}

#[test]
fn a_channel_can_hide_its_interrupt() {
    let mut dma = Bench::new();
    dma.start(0, 0, INTERRUPT | CONTROL_VALUE | 1).unwrap();
    let hidden = START & !(1 << 15);
    dma.write(register(0, CHANNEL_CONFIGURATION), hidden)
        .unwrap();
    dma.all();
    assert_eq!(dma.read(ENDED), Ok(0));
    assert_eq!(dma.read(ENDED_WITHOUT_MASK), Ok(1));
    assert_eq!(dma.0.interrupts(), 0);
}

/// See docs/hardware/dma-controller.md#stop
#[test]
fn a_halt_stops_the_channel_until_the_bit_is_0() {
    let mut dma = Bench::new();
    dma.start(0, 0, CONTROL_VALUE | 2).unwrap();
    let configuration = register(0, CHANNEL_CONFIGURATION);
    dma.write(configuration, START | HALT).unwrap();
    assert_eq!(dma.next(), Ok(None));
    // Bit 17 is 0: the channel has no data in its buffer.
    assert_eq!(dma.read(configuration), Ok(START | HALT));
    dma.write(configuration, START).unwrap();
    assert_eq!(dma.all(), [0, 1]);
}

#[test]
fn the_controller_must_be_on() {
    let mut dma = Bench::new();
    dma.start(0, 0, CONTROL_VALUE | 2).unwrap();
    dma.write(CONFIGURATION, 0).unwrap();
    assert_eq!(dma.next(), Ok(None));
    assert_eq!(dma.read(CONFIGURATION), Ok(0));
}

/// The start of dmacman 1.50 writes 0 to all registers of all channels.
#[test]
fn the_start_of_the_driver_is_complete() {
    let mut dma = Bench::new();
    dma.write(0x34, 0).unwrap();
    for channel in 0..8 {
        for offset in (0..=CHANNEL_CONFIGURATION).step_by(4) {
            assert_eq!(dma.write(register(channel, offset), 0), Ok(()));
        }
    }
    dma.write(CLEAR_ENDED, 0xFF).unwrap();
    dma.write(0x10, 0xFF).unwrap();
    assert_eq!(dma.read(0x0C), Ok(0));
    assert_eq!(dma.read(0x18), Ok(0));
}

#[test]
fn an_unknown_control_value_is_a_fault() {
    for value in [
        CONTROL_VALUE,                 // no words
        CONTROL_VALUE | 1 | 1 << 24,   // a bus bit
        CONTROL_VALUE | 1 | 1 << 27,   // the address of the device increases
        CONTROL_VALUE | 1 | 1 << 28,   // a protection bit
        (CONTROL_VALUE | 1) ^ 1 << 18, // units of 64 bits
        (CONTROL_VALUE | 1) ^ 1 << 26, // the source does not increase
    ] {
        let fault = unsupported("the control value", value);
        assert_eq!(Bench::new().start(0, 0, value), Err(fault), "{value:#x}");
    }
}

#[test]
fn an_unknown_control_value_in_a_list_is_a_fault() {
    let mut dma = Bench::new();
    let list = RAM + 0x1000;
    dma.descriptor(list, [RAM, QUEUE, 0, 1]);
    dma.start(0, list, CONTROL_VALUE | 1).unwrap();
    assert_eq!(dma.next(), Err(unsupported("the control value", 1)));
}

/// Regression: the number of words went below 0, and the emulator stopped with a panic.
#[test]
fn a_running_channel_that_loses_its_words_is_a_fault() {
    for value in [0, CONTROL_VALUE, 1] {
        let mut dma = Bench::new();
        dma.start(0, 0, CONTROL_VALUE | 3).unwrap();
        assert!(dma.0.next(AUDIO_OUTPUT, &dma.1).unwrap().is_some());
        dma.write(register(0, CONTROL), value).unwrap();
        let fault = unsupported("the control value", value);
        assert_eq!(dma.0.next(AUDIO_OUTPUT, &dma.1), Err(fault));
    }
}

#[test]
fn an_unknown_configuration_is_a_fault() {
    for value in [
        START ^ 1 << 6,  // a different device
        START ^ 1 << 1,  // a device as the source
        START ^ 1 << 12, // a different direction
        START ^ 1 << 24, // the driver always sets it
        START ^ 1 << 16, // a lock
    ] {
        let mut dma = Bench::new();
        dma.write(register(0, CONTROL), CONTROL_VALUE | 1).unwrap();
        let fault = unsupported("the configuration of a channel", value);
        let result = dma.write(register(0, CHANNEL_CONFIGURATION), value);
        assert_eq!(result, Err(fault), "{value:#x}");
    }
}

#[test]
fn an_unknown_value_is_a_fault() {
    let mut dma = Bench::new();
    for (offset, value) in [(CONFIGURATION, 2), (0x34, 1), (CLEAR_ENDED, 0x100)] {
        let fault = unsupported("the value of a register", value);
        assert_eq!(dma.write(offset, value), Err(fault));
    }
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut dma = Bench::new();
    for offset in [0x20, 0x2C, 0x38, 0x114, 0x134, 0x1F4] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(dma.read(offset), Err(fault), "{offset:#x}");
        assert_eq!(dma.write(offset, 0), Err(fault), "{offset:#x}");
    }
}
