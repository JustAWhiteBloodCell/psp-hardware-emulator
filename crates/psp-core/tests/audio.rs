use psp_core::{
    audio::{Audio, LARGEST_SOUND},
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::StateFile,
};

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
const CONVERTED_QUEUE: u32 = 0x70;

const ALL_CHANNELS: u32 = 7;
const OUTPUTS_HAVE_SPACE: u32 = 0x30;
const OUTPUT_0_HAS_SPACE: u32 = 0x10;
const OUTPUT_1_HAS_SPACE: u32 = 0x20;
const QUEUE_SIZE: u32 = 24;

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
        (CONVERTED_RATE, 0x40),
        (VOLUME, 0x7FFF),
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

/// For a sound with the rate of output 0, the driver of 1.50 writes 1, and that of 2.50 writes 5.
#[test]
fn the_rate_conversion_has_three_settings() {
    let mut audio = Bench::new();
    for value in [1, 4, 5] {
        assert_eq!(audio.write(RATE_CONVERSION, value), Ok(()));
        assert_eq!(audio.read(RATE_CONVERSION), Ok(value));
    }
}

/// From 8000 Hz to 48,000 Hz. See docs/hardware/audio.md#codes-of-the-converted-rate
#[test]
fn the_converted_rate_has_nine_codes() {
    let mut audio = Bench::new();
    for bit in 0..9 {
        assert_eq!(audio.write(CONVERTED_RATE, 1 << bit), Ok(()));
        assert_eq!(audio.read(CONVERTED_RATE), Ok(1 << bit));
    }
}

#[test]
fn an_idle_device_has_no_interrupt() {
    let mut audio = Bench::new();
    audio.write(INTERRUPT_ENABLE, ALL_CHANNELS).unwrap();
    audio.0.advance(1_000_000);
    assert_eq!(audio.read(INTERRUPT_STATE), Ok(0));
    assert_eq!(audio.0.interrupts(), 0);
}

/// The steps of the driver before it starts the DMA. See docs/hardware/audio.md#output
fn fill_and_start(audio: &mut Bench) {
    audio.write(0x38, 0x80).unwrap();
    audio.write(QUEUE_RESET, 1).unwrap();
    fill(audio);
    audio.write(RUN, 1).unwrap();
    audio.write(DMA_REQUEST, ALL_CHANNELS).unwrap();
}

fn fill(audio: &mut Bench) {
    for _ in 0..QUEUE_SIZE {
        assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUTS_HAVE_SPACE));
        audio.write(OUTPUT_QUEUE, 0x1234_5678).unwrap();
    }
}

#[test]
fn a_queue_holds_24_words() {
    let mut audio = Bench::new();
    fill(&mut audio);
    assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUT_1_HAS_SPACE));
    let fault = unsupported("a sample in a full queue at offset", OUTPUT_QUEUE);
    assert_eq!(audio.write(OUTPUT_QUEUE, 0), Err(fault));
    audio.write(QUEUE_RESET, 1).unwrap();
    assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUTS_HAVE_SPACE));
}

#[test]
fn a_reset_of_a_different_channel_keeps_the_queue() {
    let mut audio = Bench::new();
    fill(&mut audio);
    audio.write(QUEUE_RESET, 6).unwrap();
    assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUT_1_HAS_SPACE));
}

#[test]
fn the_output_uses_44100_words_each_second() {
    let mut audio = Bench::new();
    fill_and_start(&mut audio);
    assert_eq!(audio.read(ACTIVE), Ok(1));
    // One word is 222,000,000 / 44,100 = 5034.01 cycles.
    audio.0.advance(5034);
    assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUT_1_HAS_SPACE));
    audio.0.advance(1);
    assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUTS_HAVE_SPACE));
}

#[test]
fn an_output_at_48000_hz_is_faster() {
    let mut audio = Bench::new();
    fill_and_start(&mut audio);
    audio.write(0x38, 0x100).unwrap();
    audio.0.advance(4624);
    assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUT_1_HAS_SPACE));
    audio.0.advance(1);
    assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUTS_HAVE_SPACE));
}

#[test]
fn an_output_that_is_off_uses_no_words() {
    let mut audio = Bench::new();
    fill_and_start(&mut audio);
    audio.write(RUN, 0).unwrap();
    assert_eq!(audio.read(ACTIVE), Ok(0));
    audio.0.advance(1_000_000);
    assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUT_1_HAS_SPACE));
    assert_eq!(audio.read(INTERRUPT_STATE), Ok(0));
}

#[test]
fn an_output_with_no_data_gives_an_interrupt() {
    let mut audio = Bench::new();
    fill_and_start(&mut audio);
    audio.0.advance(QUEUE_SIZE * 5035);
    assert_eq!(audio.read(INTERRUPT_STATE), Ok(0));
    audio.0.advance(5035);
    assert_eq!(audio.read(INTERRUPT_STATE), Ok(1));
    assert_eq!(audio.0.interrupts(), 0);
    audio.write(INTERRUPT_ENABLE, 1).unwrap();
    assert_eq!(audio.0.interrupts(), 1 << 10);
    audio.write(RUN, 0).unwrap();
    audio.write(INTERRUPT_CLEAR, 1).unwrap();
    assert_eq!(audio.0.interrupts(), 0);
}

#[test]
fn an_output_requests_data_while_it_has_space() {
    let mut audio = Bench::new();
    audio.write(DMA_REQUEST, ALL_CHANNELS).unwrap();
    assert_eq!(audio.0.dma_requests(), 0);
    fill_and_start(&mut audio);
    assert_eq!(audio.0.dma_requests(), 0);
    audio.0.advance(5035);
    assert_eq!(audio.0.dma_requests(), 1 << 5);
    audio.write(DMA_REQUEST, 6).unwrap();
    assert_eq!(audio.0.dma_requests(), 0);
}

/// The host can play the sound, so a start loses nothing.
#[test]
fn the_host_gets_each_word_one_time() {
    let mut audio = Bench::new();
    fill_and_start(&mut audio);
    audio.0.advance(5035);
    audio.write(OUTPUT_QUEUE, 0x8765_4321).unwrap();
    let sound = audio.0.take_sound();
    assert_eq!(sound.words[..24], [0x1234_5678; 24]);
    assert_eq!(sound.words[24..], [0x8765_4321]);
    assert_eq!(audio.0.take_sound().words, []);
    assert_eq!(audio.0.warnings().len(), 0);
}

fn word(left: i16, right: i16) -> u32 {
    u32::from(right as u16) << 16 | u32::from(left as u16)
}

/// Resets the queue of output 1 and sends these words.
fn send_converted(audio: &mut Bench, volume: u32, words: &[u32]) {
    audio.write(VOLUME, volume).unwrap();
    audio.write(QUEUE_RESET, 2).unwrap();
    for word in words {
        audio.write(CONVERTED_QUEUE, *word).unwrap();
    }
}

#[test]
fn the_host_gets_the_sum_of_the_two_outputs_with_a_limit() {
    let mut audio = Bench::new();
    audio.write(0x38, 0x80).unwrap();
    audio.write(RATE_CONVERSION, 5).unwrap();
    send_converted(&mut audio, 0x8000, &[word(5, -7), word(30_000, -30_000)]);
    for word in [word(100, 200), word(10_000, -10_000)] {
        audio.write(OUTPUT_QUEUE, word).unwrap();
    }
    audio.write(RUN, 3).unwrap();
    let sound = audio.0.take_sound();
    assert_eq!(sound.words, [word(105, 193), word(i16::MAX, i16::MIN)]);
    assert_eq!(audio.0.warnings(), []);
}

/// See docs/hardware/audio.md#output-1
#[test]
fn the_volume_changes_only_output_1() {
    for (volume, expected) in [
        (0, word(0, 0)),
        (0x200, word(500, -1000)),
        (0x400, word(1000, -2000)),
        (0x8000, word(1000, -2000)),
        (0x7FFF, word(31_999, i16::MIN)),
    ] {
        let mut audio = Bench::new();
        audio.write(0x38, 0x80).unwrap();
        audio.write(RATE_CONVERSION, 5).unwrap();
        send_converted(&mut audio, volume, &[word(1000, -2000)]);
        assert_eq!(audio.0.take_sound().words, [expected], "{volume:#x}");
    }
}

/// 12,000 Hz becomes 48,000 Hz: four words from each one, on a line between two words.
#[test]
fn the_conversion_makes_a_line_between_two_words() {
    let mut audio = Bench::new();
    audio.write(0x38, 0x100).unwrap();
    audio.write(RATE_CONVERSION, 4).unwrap();
    audio.write(CONVERTED_RATE, 4).unwrap();
    send_converted(&mut audio, 0x400, &[word(400, -400), word(0, 0)]);
    let sound = audio.0.take_sound();
    assert_eq!(sound.rate, 48_000);
    let left: Vec<_> = sound.words.iter().map(|word| *word as i16).collect();
    assert_eq!(left, [0, 100, 200, 300, 400, 300, 200, 100]);
    let right: Vec<_> = sound
        .words
        .iter()
        .map(|word| (*word >> 16) as i16)
        .collect();
    assert_eq!(right, [0, -100, -200, -300, -400, -300, -200, -100]);
}

#[test]
fn a_conversion_keeps_the_time() {
    let mut audio = Bench::new();
    start_converted(&mut audio, 4, Some(0x10));
    let mut words = 0;
    for _ in 0..22_050 - QUEUE_SIZE {
        audio.0.advance(10_069);
        audio.write(CONVERTED_QUEUE, 0).unwrap();
        words += audio.0.take_sound().words.len();
    }
    assert_eq!(words, 44_100);
}

#[test]
fn the_start_of_a_conversion_gives_a_warning() {
    let mut audio = Bench::new();
    start_converted(&mut audio, 4, Some(1));
    let warnings = audio.0.warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].value, 8_000);
    assert!(warnings[0].what.contains("conversion"), "{}", warnings[0]);
}

/// Output 1 starts in the middle of a frame. The sum must have it at this time.
#[test]
fn an_output_that_starts_later_is_later_in_the_sound() {
    let mut audio = Bench::new();
    fill_and_start(&mut audio);
    for _ in 0..10 {
        audio.0.advance(5035);
        audio.write(OUTPUT_QUEUE, 0x1234_5678).unwrap();
    }
    audio.write(RATE_CONVERSION, 5).unwrap();
    send_converted(&mut audio, 0x400, &[1]);
    audio.write(RUN, 3).unwrap();
    // Output 0 used 10 words. Its other words wait for output 1.
    let words = audio.0.take_sound().words;
    assert_eq!(words[..10], [0x1234_5678; 10]);
    assert_eq!(words[10..], [0x1234_5679]);
    audio.write(RUN, 1).unwrap();
    assert_eq!(audio.0.take_sound().words, [0x1234_5678; 23]);
}

/// The silent time of an output does not stop the sound of the other one.
#[test]
fn an_output_without_data_is_silent_in_the_sum() {
    let mut audio = Bench::new();
    start_converted(&mut audio, 5, None);
    audio.write(OUTPUT_QUEUE, 1).unwrap();
    audio.write(RUN, 3).unwrap();
    audio.0.take_sound();
    for _ in 0..100 {
        audio.write(QUEUE_RESET, 1).unwrap();
        audio.write(OUTPUT_QUEUE, 1).unwrap();
        audio.0.advance(5035);
    }
    assert!(audio.0.take_sound().words.len() >= 76);
}

#[test]
fn the_sound_has_the_rate_of_the_output() {
    let mut audio = Bench::new();
    for (value, rate) in [(0x80, 44_100), (0x100, 48_000)] {
        audio.write(0x38, value).unwrap();
        assert_eq!(audio.0.take_sound().rate, rate);
    }
}

/// A run without a listener must not use more and more memory.
#[test]
fn the_sound_has_a_limit() {
    let mut audio = Bench::new();
    for _ in 0..=LARGEST_SOUND {
        audio.write(QUEUE_RESET, 1).unwrap();
        audio.write(OUTPUT_QUEUE, 1).unwrap();
    }
    assert_eq!(audio.0.take_sound().words.len(), LARGEST_SOUND);
    audio.write(QUEUE_RESET, 1).unwrap();
    audio.write(OUTPUT_QUEUE, 2).unwrap();
    assert_eq!(audio.0.take_sound().words, [2]);
}

/// Equal runs must stay equal with and without sound.
#[test]
fn a_listener_does_not_change_the_state() {
    let states = [false, true].map(|has_listener| {
        let mut audio = Bench::new();
        start_converted(&mut audio, 4, Some(1));
        audio.write(OUTPUT_QUEUE, 1).unwrap();
        audio.write(RUN, 3).unwrap();
        if has_listener {
            audio.0.take_sound();
        }
        audio.0.advance(5035);
        let mut file = StateFile::save();
        audio.0.state(&mut file).unwrap();
        file.into_bytes().unwrap()
    });
    assert!(states[0] == states[1]);
}

#[test]
fn a_start_without_a_sample_rate_is_a_fault() {
    let mut audio = Bench::new();
    let fault = unsupported("a start with the sample rate", 0);
    assert_eq!(audio.write(RUN, 1), Err(fault));
}

/// The steps of the driver for output 1, with a full queue.
fn start_converted(audio: &mut Bench, conversion: u32, code: Option<u32>) {
    audio.write(0x38, 0x80).unwrap();
    audio.write(RATE_CONVERSION, conversion).unwrap();
    if let Some(code) = code {
        audio.write(CONVERTED_RATE, code).unwrap();
    }
    audio.write(QUEUE_RESET, 2).unwrap();
    for _ in 0..QUEUE_SIZE {
        assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUTS_HAVE_SPACE));
        audio.write(CONVERTED_QUEUE, 0).unwrap();
    }
    assert_eq!(audio.read(QUEUE_STATE), Ok(OUTPUT_0_HAS_SPACE));
    audio.write(RUN, 2).unwrap();
    audio.write(DMA_REQUEST, ALL_CHANNELS).unwrap();
}

/// The CPU has 222,000,000 cycles in one second.
#[test]
fn output_1_uses_words_at_its_own_rate() {
    for (conversion, code, cycles) in [
        (4, Some(1), 27_750),
        (4, Some(0x10), 10_069),
        (4, Some(0x100), 4_625),
        (1, None, 5_035),
        (5, None, 5_035),
    ] {
        let mut audio = Bench::new();
        start_converted(&mut audio, conversion, code);
        assert_eq!(audio.read(ACTIVE), Ok(2));
        assert_eq!(audio.0.dma_requests(), 0);
        assert_eq!(audio.0.cycles_to_event(), Some(cycles));
        audio.0.advance(cycles as u32 - 1);
        assert_eq!(audio.0.dma_requests(), 0, "{code:?}");
        audio.0.advance(1);
        assert_eq!(audio.0.dma_requests(), 1 << 6, "{code:?}");
    }
}

#[test]
fn output_1_without_data_gives_its_own_interrupt() {
    let mut audio = Bench::new();
    start_converted(&mut audio, 4, Some(1));
    audio.write(INTERRUPT_ENABLE, 2).unwrap();
    audio.0.advance(QUEUE_SIZE * 27_750);
    assert_eq!(audio.read(INTERRUPT_STATE), Ok(0));
    audio.0.advance(27_750);
    assert_eq!(audio.read(INTERRUPT_STATE), Ok(2));
    assert_eq!(audio.0.interrupts(), 1 << 10);
    audio.write(INTERRUPT_CLEAR, 2).unwrap();
    assert_eq!(audio.0.interrupts(), 0);
}

/// The driver of 1.50 waits for this before a program can use output 1 again.
/// See docs/hardware/audio.md#end-of-the-data
#[test]
fn an_output_without_data_goes_off() {
    let mut audio = Bench::new();
    start_converted(&mut audio, 5, None);
    audio.write(QUEUE_RESET, 1).unwrap();
    audio.write(OUTPUT_QUEUE, 0).unwrap();
    audio.write(RUN, 3).unwrap();
    audio.0.advance(2 * 5035);
    assert_eq!(audio.read(ACTIVE), Ok(2));
    assert_eq!(audio.read(INTERRUPT_STATE), Ok(1));
    audio.0.advance(QUEUE_SIZE * 5035);
    assert_eq!(audio.read(ACTIVE), Ok(0));
    assert_eq!(audio.0.cycles_to_event(), None);
    fill_and_start(&mut audio);
    assert_eq!(audio.read(ACTIVE), Ok(1));
}

#[test]
fn the_two_outputs_run_at_the_same_time() {
    let mut audio = Bench::new();
    start_converted(&mut audio, 4, Some(1));
    audio.write(QUEUE_RESET, 1).unwrap();
    for _ in 0..QUEUE_SIZE {
        audio.write(OUTPUT_QUEUE, 0).unwrap();
    }
    audio.write(RUN, 3).unwrap();
    assert_eq!(audio.0.cycles_to_event(), Some(5035));
    audio.0.advance(5035);
    assert_eq!(audio.0.dma_requests(), 1 << 5);
    audio.0.advance(27_750 - 5035);
    assert_eq!(audio.0.dma_requests(), 1 << 5 | 1 << 6);
    audio.write(RUN, 1).unwrap();
    assert_eq!(audio.0.dma_requests(), 1 << 5);
}

#[test]
fn a_full_queue_of_output_1_accepts_no_word() {
    let mut audio = Bench::new();
    start_converted(&mut audio, 5, None);
    let fault = unsupported("a sample in a full queue at offset", CONVERTED_QUEUE);
    assert_eq!(audio.write(CONVERTED_QUEUE, 0), Err(fault));
}

/// The driver writes a setting before each start, and the setting 4 needs a code.
#[test]
fn output_1_needs_a_rate() {
    for conversion in [0, 4] {
        let mut audio = Bench::new();
        audio.write(0x38, 0x80).unwrap();
        if conversion != 0 {
            audio.write(RATE_CONVERSION, conversion).unwrap();
        }
        let fault = unsupported("a start of output 1 with the rate conversion", conversion);
        assert_eq!(audio.write(RUN, 2), Err(fault));
        assert_eq!(audio.read(ACTIVE), Ok(0));
    }
    let mut audio = Bench::new();
    start_converted(&mut audio, 5, None);
    // The setting 4 has no code here.
    let fault = unsupported("a rate conversion while output 1 is on", 4);
    assert_eq!(audio.write(RATE_CONVERSION, 4), Err(fault));
    assert_eq!(audio.read(RATE_CONVERSION), Ok(5));
    assert_eq!(audio.write(RATE_CONVERSION, 1), Ok(()));
    audio.write(CONVERTED_RATE, 1).unwrap();
    assert_eq!(audio.write(RATE_CONVERSION, 4), Ok(()));
}

#[test]
fn the_input_is_a_fault() {
    let mut audio = Bench::new();
    audio.write(0x38, 0x80).unwrap();
    for channels in 4..=ALL_CHANNELS {
        let fault = unsupported("the start of the channels", channels);
        assert_eq!(audio.write(RUN, channels), Err(fault));
        assert_eq!(audio.read(ACTIVE), Ok(0));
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
        (RATE_CONVERSION, 0),
        (RATE_CONVERSION, 6),
        (CONVERTED_RATE, 0),
        (CONVERTED_RATE, 3),
        (CONVERTED_RATE, 0x200),
        (VOLUME, 0x8001),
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
