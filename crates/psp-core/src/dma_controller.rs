//! The DMA controller for the audio. See docs/hardware/dma-controller.md.

use crate::{
    address::PhysAddr,
    device::Device,
    dma_descriptor::{BURST_BITS, COUNT_BITS, Descriptor, INTERRUPT_AT_END},
    fault::Fault,
    memory::Memory,
    saved_state::{Section, SectionId, StateError, StateFile, Value},
};

const DEVICE: &str = "DMA controller";
const LINE: u64 = 1 << 22;

const STATUS: u32 = 0x00;
const ENDED: u32 = 0x04;
const CLEAR_ENDED: u32 = 0x08;
const ERROR: u32 = 0x0C;
const CLEAR_ERROR: u32 = 0x10;
const ENDED_WITHOUT_MASK: u32 = 0x14;
const ERROR_WITHOUT_MASK: u32 = 0x18;
const ENABLED_CHANNELS: u32 = 0x1C;
const CONFIGURATION: u32 = 0x30;
const SYNCHRONIZATION: u32 = 0x34;

const CHANNELS: usize = 8;
const ALL_CHANNELS: u32 = 0xFF;
const FIRST_CHANNEL: u32 = 0x100;
const CHANNEL_SIZE: u32 = 0x20;
const CHANNEL_CONFIGURATION: u32 = 0x10;

const ENABLE: u32 = 1;
const INTERRUPTS: u32 = 0b11 << 14;
const SENDS_END: u32 = 1 << 15;
const ACTIVE: u32 = 1 << 17;
const HALT: u32 = 1 << 18;
/// From memory to audio output 0. The driver also sets bit 24.
const TO_AUDIO_OUTPUT: u32 = 1 << 24 | 1 << 11 | AUDIO_OUTPUT << 6;
const AUDIO_OUTPUT: u32 = 5;

/// Words, and only the address of the source increases.
const WORDS_TO_DEVICE: u32 = 1 << 26 | 2 << 21 | 2 << 18;
const WORD: u32 = 4;

/// One word that goes to a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transfer {
    pub destination: u32,
    pub value: u32,
}

#[derive(Default)]
struct Channel {
    descriptor: Descriptor,
    configuration: u32,
}

impl Channel {
    fn is_enabled(&self) -> bool {
        self.configuration & ENABLE != 0
    }

    fn is_running(&self) -> bool {
        self.configuration & (ENABLE | HALT) == ENABLE
    }

    fn configure(&mut self, value: u32) -> Result<(), Fault> {
        if value & ENABLE != 0 {
            if value & !(ENABLE | INTERRUPTS | ACTIVE | HALT) != TO_AUDIO_OUTPUT {
                return Err(unsupported("the configuration of a channel", value));
            }
            check_control(self.descriptor.control)?;
        }
        // The channel has no buffer, so it is never active.
        self.configuration = value & !ACTIVE;
        Ok(())
    }

    /// Takes one word, and tells if a program wants an interrupt after it.
    fn take(&mut self, memory: &Memory) -> Result<(Transfer, bool), Fault> {
        // A program can write to the register while the channel runs.
        check_control(self.descriptor.control)?;
        let descriptor = &mut self.descriptor;
        let value = memory.read(PhysAddr(descriptor.source))?;
        let transfer = Transfer {
            destination: descriptor.destination,
            value: u32::from_le_bytes(value),
        };
        descriptor.source = descriptor.source.wrapping_add(WORD);
        descriptor.control -= 1;
        let is_end = descriptor.control & COUNT_BITS == 0;
        let has_interrupt = is_end && descriptor.control & INTERRUPT_AT_END != 0;
        if is_end {
            self.continue_list(memory)?;
        }
        Ok((transfer, has_interrupt))
    }

    fn continue_list(&mut self, memory: &Memory) -> Result<(), Fault> {
        if self.descriptor.next == 0 {
            self.configuration &= !ENABLE;
            return Ok(());
        }
        self.descriptor = Descriptor::load(self.descriptor.next, memory)?;
        check_control(self.descriptor.control)
    }
}

/// Refuses a value with a bit that we do not know, or with no words.
fn check_control(value: u32) -> Result<(), Fault> {
    let known = value & !(INTERRUPT_AT_END | BURST_BITS | COUNT_BITS) == WORDS_TO_DEVICE;
    if known && value & COUNT_BITS != 0 {
        Ok(())
    } else {
        Err(unsupported("the control value", value))
    }
}

#[derive(Default)]
pub struct DmaController {
    is_on: bool,
    channels: [Channel; CHANNELS],
    /// Bit N is 1 if channel N ended and no program cleared the bit.
    ended: u32,
}

impl DmaController {
    /// The next word, if a channel serves one of the devices that request data.
    pub fn next(&mut self, requests: u32, memory: &Memory) -> Result<Option<Transfer>, Fault> {
        if !self.is_on || requests & 1 << AUDIO_OUTPUT == 0 {
            return Ok(None);
        }
        let Some(index) = self.channels.iter().position(Channel::is_running) else {
            return Ok(None);
        };
        let (transfer, has_interrupt) = self.channels[index].take(memory)?;
        self.ended |= u32::from(has_interrupt) << index;
        Ok(Some(transfer))
    }

    fn ended_with_mask(&self) -> u32 {
        self.ended & self.channels_with(|channel| channel.configuration & SENDS_END != 0)
    }

    fn channels_with(&self, condition: impl Fn(&Channel) -> bool) -> u32 {
        (0..).zip(&self.channels).fold(0, |bits, (index, channel)| {
            bits | u32::from(condition(channel)) << index
        })
    }

    /// The channel of a register, and the offset in this channel.
    fn channel(&mut self, offset: u32) -> Result<(&mut Channel, u32), Fault> {
        let inside = offset.checked_sub(FIRST_CHANNEL);
        inside
            .and_then(|inside| {
                let channel = self.channels.get_mut((inside / CHANNEL_SIZE) as usize)?;
                Some((channel, inside % CHANNEL_SIZE))
            })
            .ok_or(unknown_register(offset))
    }
}

impl Device for DmaController {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            STATUS | ENDED => Ok(self.ended_with_mask()),
            ENDED_WITHOUT_MASK => Ok(self.ended),
            // An error is a fault.
            ERROR | ERROR_WITHOUT_MASK | SYNCHRONIZATION => Ok(0),
            ENABLED_CHANNELS => Ok(self.channels_with(Channel::is_enabled)),
            CONFIGURATION => Ok(self.is_on.into()),
            _ => {
                let (channel, inside) = self.channel(offset)?;
                if inside == CHANNEL_CONFIGURATION {
                    return Ok(channel.configuration);
                }
                let register = channel.descriptor.register(inside);
                register.copied().ok_or(unknown_register(offset))
            }
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            CONFIGURATION if value <= 1 => self.is_on = value == 1,
            SYNCHRONIZATION if value == 0 => {}
            CLEAR_ENDED if value <= ALL_CHANNELS => self.ended &= !value,
            CLEAR_ERROR if value <= ALL_CHANNELS => {}
            CONFIGURATION | SYNCHRONIZATION | CLEAR_ENDED | CLEAR_ERROR => {
                return Err(unsupported("the value of a register", value));
            }
            _ => {
                let (channel, inside) = self.channel(offset)?;
                if inside == CHANNEL_CONFIGURATION {
                    return channel.configure(value);
                }
                let register = channel.descriptor.register(inside);
                *register.ok_or(unknown_register(offset))? = value;
            }
        }
        Ok(())
    }

    fn interrupts(&self) -> u64 {
        if self.ended_with_mask() == 0 { 0 } else { LINE }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            is_on,
            channels,
            ended,
        } = self;
        file.section(id, |section| {
            section.value(is_on)?;
            section.value(channels)?;
            section.value(ended)?;
            section.check(*ended <= ALL_CHANNELS, "the number of a channel")
        })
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

impl Value for Channel {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            descriptor,
            configuration,
        } = self;
        section.value(descriptor)?;
        section.value(configuration)?;
        let has_words = self.descriptor.control & COUNT_BITS != 0;
        section.check(
            has_words || !self.is_running(),
            "a running channel without words",
        )
    }
}
