//! The signals with a variable pulse width. See docs/hardware/pwm.md.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{Section, SectionId, StateError, StateFile, Value},
};

const DEVICE: &str = "PWM";
const CHANNELS: usize = 3;
const CHANNEL_SIZE: u32 = 0x20;

const DIVISOR: u32 = 0x00;
const RUN: u32 = 0x04;
const UPDATE: u32 = 0x08;
const TIME_1: u32 = 0x10;
const TIME_2: u32 = 0x14;

/// The signals go to no part of the emulator, so the registers only keep their values.
#[derive(Default)]
pub struct Pwm([Channel; CHANNELS]);

#[derive(Default)]
struct Channel {
    divisor: u32,
    run: u32,
    /// Always 0, because an update ends immediately.
    update: u32,
    times: [u32; 2],
}

impl Pwm {
    /// The register and its known bits.
    fn register(&mut self, offset: u32) -> Result<(&mut u32, u32), Fault> {
        let unknown = Fault::Register {
            device: DEVICE,
            offset,
        };
        let index = (offset / CHANNEL_SIZE) as usize;
        let channel = self.0.get_mut(index).ok_or(unknown)?;
        match offset % CHANNEL_SIZE {
            DIVISOR => Ok((&mut channel.divisor, 0x3F)),
            RUN => Ok((&mut channel.run, 1)),
            UPDATE => Ok((&mut channel.update, 1)),
            TIME_1 => Ok((&mut channel.times[0], 0xFFFF)),
            TIME_2 => Ok((&mut channel.times[1], 0xFFFF)),
            _ => Err(unknown),
        }
    }
}

impl Device for Pwm {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.register(offset).map(|(register, _)| *register)
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let (register, bits) = self.register(offset)?;
        if value & !bits != 0 {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "the value of a channel register",
                value,
            });
        }
        if offset % CHANNEL_SIZE != UPDATE {
            *register = value;
        }
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self(channels) = self;
        file.section(id, |section| section.value(channels))
    }
}

impl Value for Channel {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            divisor,
            run,
            // It is always 0.
            update: _,
            times,
        } = self;
        section.value(divisor)?;
        section.value(run)?;
        section.value(times)
    }
}
