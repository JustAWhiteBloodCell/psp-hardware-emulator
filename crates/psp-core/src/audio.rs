//! The audio output and input. See docs/hardware/audio.md.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    rate::Rate,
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

/// The request line of output 0 at the DMA controller.
const OUTPUT_REQUEST: u32 = 1 << 5;
const LINE: u64 = 1 << 10;
/// The only channel that can start.
const OUTPUT: u32 = 1 << 0;
const OUTPUT_HAS_SPACE: u32 = 1 << 4;
const CONVERTED_OUTPUT_HAS_SPACE: u32 = 1 << 5;
/// The driver writes this number of words before the start.
const QUEUE_SIZE: u32 = 24;

/// Output 0 uses its words at the correct time, but nobody hears them.
pub struct Audio {
    registers: [u32; REGISTERS],
    queued_words: u32,
    rate: Rate,
    interrupt_state: u32,
    warnings: Warnings,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            registers: [0; REGISTERS],
            queued_words: 0,
            rate: Rate::default(),
            interrupt_state: 0,
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl Audio {
    /// The devices that request data from the DMA controller. Bit N is request line N.
    pub fn dma_requests(&self) -> u32 {
        let is_on = self.register(RUN) & self.register(DMA_REQUEST) & OUTPUT != 0;
        if is_on && self.has_space() {
            OUTPUT_REQUEST
        } else {
            0
        }
    }

    fn register(&self, offset: u32) -> u32 {
        self.registers[offset as usize / 4]
    }

    fn has_space(&self) -> bool {
        self.queued_words < QUEUE_SIZE
    }

    fn queue_state(&self) -> u32 {
        if self.has_space() {
            OUTPUT_HAS_SPACE | CONVERTED_OUTPUT_HAS_SPACE
        } else {
            CONVERTED_OUTPUT_HAS_SPACE
        }
    }

    fn add_word(&mut self) -> Result<(), Fault> {
        if !self.has_space() {
            return Err(unsupported(
                "a sample in a full queue at offset",
                OUTPUT_QUEUE,
            ));
        }
        self.queued_words += 1;
        Ok(())
    }

    /// Does the work of a write that is more than a new value in the register.
    fn apply(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        match offset {
            RUN => self.run(value)?,
            QUEUE_RESET if value & OUTPUT != 0 => self.queued_words = 0,
            INTERRUPT_CLEAR => self.interrupt_state &= !value,
            RATE_1 => self.rate = words_per_second(value),
            _ => {}
        }
        Ok(())
    }

    fn run(&mut self, channels: u32) -> Result<(), Fault> {
        if channels & !OUTPUT != 0 {
            return Err(unsupported("the start of the channels", channels));
        }
        if channels & !self.register(RUN) == 0 {
            return Ok(());
        }
        if self.register(RATE_1) == 0 {
            return Err(unsupported("a start with the sample rate", 0));
        }
        self.warnings.add("played no sound of output", 0);
        Ok(())
    }
}

/// See docs/hardware/audio.md#registers
fn words_per_second(rate: u32) -> Rate {
    // A part of the timer clock of 48 MHz.
    if rate == RATE_48000 {
        Rate::new(1, 1000)
    } else {
        Rate::new(147, 160_000)
    }
}

impl Device for Audio {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            ACTIVE => Ok(self.register(RUN)),
            INTERRUPT_STATE => Ok(self.interrupt_state),
            QUEUE_STATE => Ok(self.queue_state()),
            INTERRUPT_CLEAR | QUEUE_RESET => Err(unknown_register(offset)),
            _ => {
                accepts(offset, 0)?;
                Ok(self.register(offset))
            }
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            OUTPUT_QUEUE => return self.add_word(),
            CONVERTED_QUEUE => {
                return Err(unsupported("a sample in the queue at offset", offset));
            }
            _ => {}
        }
        if !accepts(offset, value)? {
            return Err(unsupported("the value of a register", value));
        }
        self.apply(offset, value)?;
        self.registers[offset as usize / 4] = value;
        Ok(())
    }

    fn interrupts(&self) -> u64 {
        if self.interrupt_state & self.register(INTERRUPT_ENABLE) == 0 {
            0
        } else {
            LINE
        }
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    /// The output needs a word that is not there, or its full queue can request data again.
    fn cycles_to_event(&self) -> Option<u64> {
        if self.register(RUN) & OUTPUT == 0 {
            return None;
        }
        let requests_data = self.register(DMA_REQUEST) & OUTPUT != 0;
        let words = if requests_data && !self.has_space() {
            1
        } else {
            self.queued_words + 1
        };
        self.rate.cpu_cycles_until(words.into())
    }

    fn advance(&mut self, cycles: u32) {
        if self.register(RUN) & OUTPUT == 0 {
            return;
        }
        let words = self.rate.cycles(cycles);
        if words > u64::from(self.queued_words) {
            self.queued_words = 0;
            self.interrupt_state |= OUTPUT;
        } else {
            self.queued_words -= words as u32;
        }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            registers,
            queued_words,
            rate,
            interrupt_state,
            warnings,
        } = self;
        file.section(id, |section| {
            section.value(registers)?;
            section.value(queued_words)?;
            section.check(*queued_words <= QUEUE_SIZE, "the words in the queue")?;
            section.value(rate)?;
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
        RATE_CONVERSION => Ok(matches!(value, 1 | 4)),
        CONVERTED_RATE | VOLUME => Ok(value <= 0xFFFF),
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
