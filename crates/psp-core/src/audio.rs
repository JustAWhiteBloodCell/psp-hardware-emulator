//! The audio outputs. See docs/hardware/audio.md.

mod mixer;
mod output;

use self::{mixer::Mixer, output::Output};
use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    warning::{Warning, Warnings},
};

const DEVICE: &str = "audio";
const REGISTERS: usize = 0x54 / 4;

const POWER: u32 = 0x00;
const RUN: u32 = 0x04;
const DMA_REQUEST: u32 = 0x08;
const ACTIVE: u32 = 0x0C;
const OUTPUT_SELECT: u32 = 0x10;
const UNKNOWN_14: u32 = 0x14;
const UNKNOWN_18: u32 = 0x18;
const INTERRUPT_STATE: u32 = 0x1C;
const INTERRUPT_CLEAR: u32 = 0x20;
const INTERRUPT_ENABLE: u32 = 0x24;
const QUEUE_STATE: u32 = 0x28;
const QUEUE_RESET: u32 = 0x2C;
const RATE_1: u32 = 0x38;
const RATE_2: u32 = 0x3C;
const RATE_CONVERSION: u32 = 0x40;
const CONVERTED_RATE: u32 = 0x44;
const VOLUME: u32 = 0x50;
const OUTPUT_QUEUE: u32 = 0x60;
const CONVERTED_QUEUE: u32 = 0x70;

const CHANNELS: u32 = 7;
const UNKNOWN_14_VALUE: u32 = 0x1208;
const RATE_44100: u32 = 0x80;
const RATE_48000: u32 = 0x100;

/// See docs/hardware/audio.md#codes-of-the-converted-rate
const CONVERTED_RATES: [u32; 9] = [
    8_000, 11_025, 12_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000,
];
const CONVERTED: u32 = 4;
/// Output 1 then has the rate of output 0. See docs/hardware/audio.md#output-1
const WITHOUT_CONVERSION: [u32; 2] = [1, 5];

/// Output 0 has this line at the DMA controller, and output 1 has the next one.
const FIRST_REQUEST: usize = 5;
/// The bit of output 0 in the queue state. Output 1 has the next one.
const FIRST_SPACE: usize = 4;
const LINE: u64 = 1 << 10;
/// The channels that can start. Bit N is output N.
const OUTPUTS: u32 = 3;

/// More than the words of 10 frames. The machine loses the subsequent words.
pub const LARGEST_SOUND: usize = 8192;

/// The sum of the two outputs. See docs/hardware/audio.md#sound-for-the-host
pub struct Sound {
    /// The words in one second.
    pub rate: u32,
    /// Each word has one sample of 16 bits for each of the two channels.
    pub words: Vec<u32>,
}

/// Each output uses its words at the correct time.
pub struct Audio {
    registers: [u32; REGISTERS],
    outputs: [Output; 2],
    interrupt_state: u32,
    warnings: Warnings,
    mixer: Mixer,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            registers: [0; REGISTERS],
            outputs: Default::default(),
            interrupt_state: 0,
            warnings: Warnings::new(DEVICE),
            mixer: Mixer::default(),
        }
    }
}

impl Audio {
    /// The words since the last call.
    pub fn take_sound(&mut self) -> Sound {
        Sound {
            rate: self.output_0_rate(),
            words: self.mixer.take(self.is_on(0) && self.is_on(1)),
        }
    }

    /// The devices that request data from the DMA controller. Bit N is request line N.
    pub fn dma_requests(&self) -> u32 {
        let ready = self.queues_with_space() & self.register(RUN) & self.register(DMA_REQUEST);
        ready << FIRST_REQUEST
    }

    fn register(&self, offset: u32) -> u32 {
        self.registers[offset as usize / 4]
    }

    fn is_on(&self, output: usize) -> bool {
        self.register(RUN) >> output & 1 != 0
    }

    /// Bit N is output N.
    fn queues_with_space(&self) -> u32 {
        let [first, second] = &self.outputs;
        u32::from(second.has_space()) << 1 | u32::from(first.has_space())
    }

    /// See docs/hardware/audio.md#registers
    fn output_0_rate(&self) -> u32 {
        if self.register(RATE_1) == RATE_48000 {
            48_000
        } else {
            44_100
        }
    }

    /// Nothing if the registers select no rate for output 1. See docs/hardware/audio.md#output-1
    fn output_1_rate(&self) -> Option<u32> {
        self.rate_with(self.register(RATE_CONVERSION))
    }

    /// The rate of output 1 with this value in the rate conversion.
    fn rate_with(&self, conversion: u32) -> Option<u32> {
        match conversion {
            CONVERTED => {
                let bit = self.register(CONVERTED_RATE).trailing_zeros();
                CONVERTED_RATES.get(bit as usize).copied()
            }
            _ => WITHOUT_CONVERSION
                .contains(&conversion)
                .then(|| self.output_0_rate()),
        }
    }

    fn add_word(&mut self, output: usize, word: u32) -> Result<(), Fault> {
        let queue = &self.outputs[output];
        if !queue.has_space() {
            let offset = [OUTPUT_QUEUE, CONVERTED_QUEUE][output];
            return Err(unsupported("a sample in a full queue at offset", offset));
        }
        let is_start = queue.queued_words() == 0 && !self.is_on(output);
        self.outputs[output].add_word();
        if is_start {
            self.mixer.begin(output, self.waiting_words(1 - output));
        }
        self.send_to_host(output, word);
        Ok(())
    }

    /// The words in the queue, at the rate of the sound for the host.
    fn waiting_words(&self, output: usize) -> usize {
        let words = self.outputs[output].queued_words();
        let from = match output {
            0 => self.output_0_rate(),
            _ => self.output_1_rate().unwrap_or(self.output_0_rate()),
        };
        (words * self.output_0_rate() / from) as usize
    }

    fn send_to_host(&mut self, output: usize, word: u32) {
        let to = self.output_0_rate();
        if output == 0 {
            self.mixer.add(word);
        } else if let Some(from) = self.output_1_rate() {
            let volume = self.register(VOLUME);
            self.mixer.add_converted(word, volume, from, to);
        }
    }

    /// Output 1 has a different rate, and we do not know how a console converts it.
    fn warn_about_conversion(&mut self) {
        if let Some(rate) = self.output_1_rate()
            && rate != self.output_0_rate()
        {
            let what = "the conversion of the sample rate for the host is a guess, from";
            self.warnings.add(what, rate);
        }
    }

    /// Refuses a value that is correct alone, but not with the other registers.
    fn check(&self, offset: u32, value: u32) -> Result<(), Fault> {
        match offset {
            RUN => self.check_start(value),
            RATE_CONVERSION if self.is_on(1) && self.rate_with(value).is_none() => {
                Err(unsupported("a rate conversion while output 1 is on", value))
            }
            _ => Ok(()),
        }
    }

    fn check_start(&self, channels: u32) -> Result<(), Fault> {
        if channels & !OUTPUTS != 0 {
            return Err(unsupported("the start of the channels", channels));
        }
        let started = channels & !self.register(RUN);
        if started != 0 && self.register(RATE_1) == 0 {
            return Err(unsupported("a start with the sample rate", 0));
        }
        if started & 2 != 0 && self.output_1_rate().is_none() {
            let conversion = self.register(RATE_CONVERSION);
            let what = "a start of output 1 with the rate conversion";
            return Err(unsupported(what, conversion));
        }
        Ok(())
    }

    /// Does the work of a write that is more than a new value in the register.
    fn apply(&mut self, offset: u32, value: u32) {
        match offset {
            QUEUE_RESET => {
                for (index, output) in self.outputs.iter_mut().enumerate() {
                    if value >> index & 1 != 0 {
                        output.clear();
                    }
                }
            }
            INTERRUPT_CLEAR => self.interrupt_state &= !value,
            RATE_1 | RATE_CONVERSION | CONVERTED_RATE => self.set_rates(),
            _ => {}
        }
    }

    fn set_rates(&mut self) {
        let rates = [Some(self.output_0_rate()), self.output_1_rate()];
        for (output, rate) in self.outputs.iter_mut().zip(rates) {
            if let Some(rate) = rate {
                output.set_rate(rate);
            }
        }
    }
}

impl Device for Audio {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            ACTIVE => Ok(self.register(RUN)),
            INTERRUPT_STATE => Ok(self.interrupt_state),
            QUEUE_STATE => Ok(self.queues_with_space() << FIRST_SPACE),
            INTERRUPT_CLEAR | QUEUE_RESET => Err(unknown_register(offset)),
            _ => {
                accepts(offset, 0)?;
                Ok(self.register(offset))
            }
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            OUTPUT_QUEUE => return self.add_word(0, value),
            CONVERTED_QUEUE => return self.add_word(1, value),
            _ => {}
        }
        if !accepts(offset, value)? {
            return Err(unsupported("the value of a register", value));
        }
        self.check(offset, value)?;
        let starts_output_1 = offset == RUN && value & 2 != 0 && !self.is_on(1);
        self.registers[offset as usize / 4] = value;
        if starts_output_1 {
            self.warn_about_conversion();
        }
        self.apply(offset, value);
        Ok(())
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    fn interrupts(&self) -> u64 {
        if self.interrupt_state & self.register(INTERRUPT_ENABLE) == 0 {
            0
        } else {
            LINE
        }
    }

    fn cycles_to_event(&self) -> Option<u64> {
        let outputs = self.outputs.iter().enumerate();
        let running = outputs.filter(|(index, _)| self.is_on(*index));
        running
            .filter_map(|(index, output)| {
                output.cycles_to_event(self.register(DMA_REQUEST) >> index & 1 != 0)
            })
            .min()
    }

    fn advance(&mut self, cycles: u32) {
        for index in 0..self.outputs.len() {
            if !self.is_on(index) {
                continue;
            }
            let absent = self.outputs[index].advance(cycles);
            if absent == 0 {
                continue;
            }
            self.interrupt_state |= 1 << index;
            // The other output continues, so the sum needs the silent time.
            if self.is_on(1 - index) {
                (0..absent).for_each(|_| self.send_to_host(index, 0));
            }
        }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 3,
        };
        let Self {
            registers,
            outputs,
            interrupt_state,
            warnings,
            mixer: _,
        } = self;
        file.section(id, |section| {
            section.value(registers)?;
            section.value(outputs)?;
            section.value(interrupt_state)?;
            section.value(warnings)
        })
    }
}

/// Tells if we know the meaning of this value in a register that a program can write.
fn accepts(offset: u32, value: u32) -> Result<bool, Fault> {
    match offset {
        POWER => Ok(value <= 1),
        RUN | DMA_REQUEST | OUTPUT_SELECT | INTERRUPT_CLEAR | INTERRUPT_ENABLE | QUEUE_RESET => {
            Ok(value <= CHANNELS)
        }
        UNKNOWN_14 => Ok(value == UNKNOWN_14_VALUE),
        UNKNOWN_18 => Ok(value == 0),
        RATE_1 | RATE_2 => Ok(matches!(value, RATE_44100 | RATE_48000)),
        RATE_CONVERSION => Ok(value == CONVERTED || WITHOUT_CONVERSION.contains(&value)),
        CONVERTED_RATE => Ok(value.is_power_of_two() && value <= RATE_48000),
        VOLUME => Ok(value <= 0x8000),
        _ => Err(unknown_register(offset)),
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
