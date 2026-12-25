//! The volume of the speakers. See docs/hardware/audio.md#sound-for-the-host

/// The level code that does not change the sound. Each step is 1 dB.
const ZERO_DB: f32 = 121.0;

/// The factors for the left and the right samples.
#[derive(Clone, Copy)]
pub struct Volume([f32; 2]);

impl Volume {
    /// From the level codes of the audio codec. Nothing is silence.
    pub fn new(levels: [Option<u8>; 2]) -> Self {
        Self(levels.map(|level| level.map_or(0.0, factor)))
    }

    /// Changes the two samples of a word.
    pub fn apply(self, word: u32) -> u32 {
        let Self([left, right]) = self;
        let right = scale((word >> 16) as i16, right);
        u32::from(right) << 16 | u32::from(scale(word as i16, left))
    }
}

fn factor(level: u8) -> f32 {
    10_f32.powf((f32::from(level) - ZERO_DB) / 20.0)
}

/// The conversion keeps a loud sample in its range.
fn scale(sample: i16, factor: f32) -> u16 {
    (f32::from(sample) * factor).round() as i16 as u16
}
