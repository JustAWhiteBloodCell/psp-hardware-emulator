use psp_core::{
    address::PhysAddr,
    device::Device,
    dma_controller::{DmaController, SecondDmaController, Transfer},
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

/// The values of mscm.prx 1.50 for port B and the FIFO.
const MEMORY_STICK: u32 = 1 << 1;
const FROM_STICK: u32 = 0x0100_D003;
const TO_STICK: u32 = 0x0100_C841;
/// Only the address of the destination increases.
const CONTROL_FROM_STICK: u32 = 0x0848_9000;
const PORT_B: u32 = 0x1D20_0028;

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

    /// Moves words between port B and the RAM.
    fn start_stick(&mut self, channel: u32, start: u32, words: u32) -> Result<(), Fault> {
        let (source, destination, control) = if start == FROM_STICK {
            (PORT_B, RAM, CONTROL_FROM_STICK)
        } else {
            (RAM, PORT_B, CONTROL_VALUE)
        };
        let control = INTERRUPT | control | words;
        for (index, value) in (0..).zip([source, destination, 0, control, start]) {
            self.write(register(channel, 4 * index), value)?;
        }
        Ok(())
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
            .map(value)
            .collect()
    }
}

/// The value of a word that goes to a device.
fn value(transfer: Transfer) -> u32 {
    match transfer {
        Transfer::ToDevice { value, .. } => value,
        Transfer::ToMemory { .. } => panic!("the word goes to the memory"),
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
        let transfer = Transfer::ToDevice {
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
    assert_eq!(dma.next().unwrap().map(value), Some(0));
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

/// The value of audio.prx 2.50 for output 1.
#[test]
fn a_channel_sends_words_to_output_1() {
    const CONVERTED_QUEUE: u32 = 0x1E00_0070;
    let mut dma = Bench::new();
    let start = START ^ (5 ^ 6) << 6;
    for (index, value) in (0..).zip([RAM, CONVERTED_QUEUE, 0, CONTROL_VALUE | 1, start]) {
        dma.write(register(0, 4 * index), value).unwrap();
    }
    assert_eq!(dma.0.next(AUDIO_OUTPUT, &dma.1), Ok(None));
    let transfer = Transfer::ToDevice {
        destination: CONVERTED_QUEUE,
        value: 0,
    };
    assert_eq!(dma.0.next(1 << 6, &dma.1), Ok(Some(transfer)));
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

/// See docs/hardware/memory-stick.md#dma
#[test]
fn a_channel_takes_words_from_the_memory_stick() {
    let mut dma = Bench::new();
    dma.start_stick(0, FROM_STICK, 2).unwrap();
    assert_eq!(dma.0.next(!MEMORY_STICK, &dma.1), Ok(None));
    for destination in [RAM, RAM + 4] {
        assert_eq!(dma.0.interrupts(), 0);
        let transfer = Transfer::ToMemory {
            source: PORT_B,
            destination,
        };
        assert_eq!(dma.0.next(MEMORY_STICK, &dma.1), Ok(Some(transfer)));
    }
    assert_eq!(dma.0.next(MEMORY_STICK, &dma.1), Ok(None));
    assert_eq!(dma.read(register(0, 0)), Ok(PORT_B));
    assert_eq!(dma.read(register(0, 4)), Ok(RAM + 8));
    assert_eq!(dma.0.interrupts(), 1 << 22);
}

#[test]
fn a_channel_sends_words_to_the_memory_stick() {
    let mut dma = Bench::new();
    dma.start_stick(0, TO_STICK, 2).unwrap();
    assert_eq!(dma.0.next(!MEMORY_STICK, &dma.1), Ok(None));
    for value in 0..2 {
        let transfer = Transfer::ToDevice {
            destination: PORT_B,
            value,
        };
        assert_eq!(dma.0.next(MEMORY_STICK, &dma.1), Ok(Some(transfer)));
    }
    assert_eq!(dma.0.interrupts(), 1 << 22);
}

#[test]
fn each_request_gets_the_channel_of_its_device() {
    let mut dma = Bench::new();
    dma.start_stick(0, FROM_STICK, 1).unwrap();
    dma.start(1, 0, CONTROL_VALUE | 1).unwrap();
    assert_eq!(
        dma.0.next(AUDIO_OUTPUT, &dma.1).unwrap().map(value),
        Some(0)
    );
    let transfer = dma.0.next(AUDIO_OUTPUT | MEMORY_STICK, &dma.1).unwrap();
    assert!(matches!(transfer, Some(Transfer::ToMemory { .. })));
}

#[test]
fn the_control_value_must_have_the_direction_of_the_channel() {
    for (start, control) in [(FROM_STICK, CONTROL_VALUE), (TO_STICK, CONTROL_FROM_STICK)] {
        let mut dma = Bench::new();
        dma.write(register(0, CONTROL), control | 1).unwrap();
        let fault = unsupported("the control value", control | 1);
        let result = dma.write(register(0, CHANNEL_CONFIGURATION), start);
        assert_eq!(result, Err(fault));
    }
}

/// Port A is only for an old stick, and the PSP-1000 uses one interface.
#[test]
fn the_other_devices_of_the_memory_stick_are_faults() {
    for (start, control) in [
        (0x0100_D001, CONTROL_FROM_STICK),
        (0x0100_D009, CONTROL_FROM_STICK),
        (0x0100_C801, CONTROL_VALUE),
        (0x0100_C901, CONTROL_VALUE),
    ] {
        let mut dma = Bench::new();
        dma.write(register(0, CONTROL), control | 1).unwrap();
        let fault = unsupported("the configuration of a channel", start);
        let result = dma.write(register(0, CHANNEL_CONFIGURATION), start);
        assert_eq!(result, Err(fault), "{start:#x}");
    }
}

/// See docs/hardware/dma.md#addresses
#[test]
fn the_mark_of_a_user_address_has_no_effect() {
    const USER: u32 = 1 << 30;
    let mut dma = Bench::new();
    dma.start_stick(0, FROM_STICK, 1).unwrap();
    dma.write(register(0, 4), USER | RAM).unwrap();
    let transfer = Transfer::ToMemory {
        source: PORT_B,
        destination: RAM,
    };
    assert_eq!(dma.0.next(MEMORY_STICK, &dma.1), Ok(Some(transfer)));

    dma.start_stick(0, TO_STICK, 1).unwrap();
    dma.write(register(0, 0), USER | (RAM + 8)).unwrap();
    let transfer = dma.0.next(MEMORY_STICK, &dma.1).unwrap();
    assert_eq!(transfer.map(value), Some(2));
}

/// dmacman.prx 6.61 does this with all channels before a new program starts.
#[test]
fn a_program_can_stop_the_second_controller() {
    let mut memory = Memory::new([0; 0x1000]);
    let mut second = SecondDmaController::default();
    for channel in 0..8 {
        let at = register(channel, CHANNEL_CONFIGURATION);
        assert_eq!(second.read(at), Ok(0));
        second.write(at, HALT, &mut memory).unwrap();
        assert_eq!(second.read(at), Ok(HALT));
        second.write(at, 0, &mut memory).unwrap();
    }
    for (offset, value) in [(CONFIGURATION, 0), (CLEAR_ENDED, 0xFF), (0x10, 0xFF)] {
        second.write(offset, value, &mut memory).unwrap();
    }
    assert_eq!(second.interrupts(), 0);
}

/// We do not know the devices of this controller.
#[test]
fn a_channel_of_the_second_controller_cannot_start() {
    let mut memory = Memory::new([0; 0x1000]);
    let mut second = SecondDmaController::default();
    second.write(CONFIGURATION, 1, &mut memory).unwrap();
    let start = register(7, CHANNEL_CONFIGURATION);
    let fault = Fault::Unsupported {
        device: "second DMA controller",
        what: "the start of a channel with the configuration",
        value: START,
    };
    assert_eq!(second.write(start, START, &mut memory), Err(fault));
}
