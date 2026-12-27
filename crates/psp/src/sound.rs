//! Plays the sound of the console. See docs/design.md#interfaces

use crate::volume::Volume;
use psp_core::audio::Sound;
use sdl3::{
    Error,
    audio::{AudioFormat, AudioSpec, AudioStreamOwner},
};

const CHANNELS: i32 = 2;
const WORD: usize = size_of::<u32>();

/// The parts of a second. The sound is late by the first one, so that a slow frame makes no gap.
const SILENCE: usize = 20;
const LARGEST_BUFFER: usize = 7;
/// With fewer words than this, the device has nothing to play. SDL can keep the last words, so the
/// number does not always become 0.
const EMPTY_BUFFER: usize = 1000;

/// Uses the sound device of the host only after the first sound.
#[derive(Default)]
pub enum Speaker {
    #[default]
    Closed,
    Open {
        rate: u32,
        stream: AudioStreamOwner,
        buffer: Buffer,
    },
    /// The host has no device that we can use.
    Absent,
}

impl Speaker {
    /// Never waits. An error gives one warning, and the run continues without sound.
    pub fn play(&mut self, sound: &Sound, volume: Volume) {
        if sound.words.is_empty() {
            return;
        }
        if let Err(error) = self.try_to_play(sound, volume) {
            eprintln!("warning: cannot play the sound: {error}");
            *self = Self::Absent;
        }
    }

    fn try_to_play(&mut self, sound: &Sound, volume: Volume) -> Result<(), Error> {
        let buffer = match self {
            Self::Absent => return Ok(()),
            Self::Open { rate, .. } if *rate == sound.rate => None,
            Self::Open { buffer, .. } => Some(std::mem::take(buffer)),
            Self::Closed => Some(Buffer::default()),
        };
        if let Some(buffer) = buffer {
            *self = Self::Open {
                rate: sound.rate,
                stream: open(sound.rate)?,
                buffer,
            };
        }
        let Self::Open { stream, buffer, .. } = self else {
            return Ok(());
        };
        let queued = usize::try_from(stream.queued_bytes()?).unwrap_or(0) / WORD;
        let Some(silence) = buffer.silence_before(queued, sound.words.len(), sound.rate) else {
            return Ok(());
        };
        let mut bytes = vec![0; silence * WORD];
        let words = sound.words.iter().map(|word| volume.apply(*word));
        bytes.extend(words.flat_map(u32::to_le_bytes));
        stream.put_data(&bytes)
    }

    /// Call this at the end of the run.
    pub fn show_warning(&self) {
        if let Self::Open { buffer, .. } = self
            && let Some(warning) = buffer.warning()
        {
            eprintln!("warning: {warning}");
        }
    }
}

/// The rules for the words that SDL did not play yet.
#[derive(Default)]
pub struct Buffer {
    lost: usize,
}

impl Buffer {
    /// The words of silence before the new words. It is nothing if the new words have no space.
    pub fn silence_before(&mut self, queued: usize, new: usize, rate: u32) -> Option<usize> {
        let rate = rate as usize;
        if queued < rate / EMPTY_BUFFER {
            Some(rate / SILENCE)
        } else if queued + new <= rate / LARGEST_BUFFER {
            Some(0)
        } else {
            self.lost += new;
            None
        }
    }

    pub fn warning(&self) -> Option<String> {
        let lost = self.lost;
        (lost != 0).then(|| format!("the sound device was too slow and lost {lost} samples"))
    }
}

fn open(rate: u32) -> Result<AudioStreamOwner, Error> {
    let format = AudioSpec {
        freq: rate.try_into().ok(),
        channels: Some(CHANNELS),
        format: Some(AudioFormat::S16LE),
    };
    let device = sdl3::init()?.audio()?.default_playback_device();
    let stream = device.open_device_stream(Some(&format))?;
    stream.resume()?;
    Ok(stream)
}
