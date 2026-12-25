//! Adds the sounds of the two outputs for the host. The hardware does not have these lists.
//! See docs/hardware/audio.md#sound-for-the-host

use super::LARGEST_SOUND;

/// The volume that does not change the sound. See docs/hardware/audio.md#output-1
const FULL_VOLUME: i32 = 0x400;
/// The driver writes it at its start, and it has the effect of the full volume.
const START_VOLUME: u32 = 0x8000;

/// The words that the host did not take. All of them have the rate of output 0.
#[derive(Default)]
pub(super) struct Mixer {
    words: [Vec<u32>; 2],
    converter: Converter,
}

impl Mixer {
    /// An output starts, and the other one did not play its last `waiting` words until now.
    pub(super) fn begin(&mut self, output: usize, waiting: usize) {
        let now = self.words[1 - output].len().saturating_sub(waiting);
        if self.words[output].len() < now {
            self.words[output].resize(now, 0);
        }
        if output == 1 {
            self.converter = Converter::default();
        }
    }

    pub(super) fn add(&mut self, word: u32) {
        push(&mut self.words[0], word);
    }

    /// Adds a word of output 1. The rates are words in one second.
    pub(super) fn add_converted(&mut self, word: u32, volume: u32, from: u32, to: u32) {
        let word = change_volume(word, volume);
        let words = &mut self.words[1];
        if from == to {
            push(words, word);
        } else {
            self.converter
                .convert(word, from, to, |word| push(words, word));
        }
    }

    /// If the two outputs are on, the words of one output wait for the words of the other one.
    pub(super) fn take(&mut self, are_both_on: bool) -> Vec<u32> {
        let [first, second] = self.words.each_ref().map(Vec::len);
        let length = if are_both_on {
            first.min(second)
        } else {
            first.max(second)
        };
        let [first, second] = self.words.each_mut().map(|words| {
            let rest = words.split_off(length.min(words.len()));
            let mut taken = std::mem::replace(words, rest);
            taken.resize(length, 0);
            taken
        });
        let pairs = first.into_iter().zip(second);
        pairs.map(|(first, second)| add(first, second)).collect()
    }
}

/// Makes a straight line between two words. This is a `guess`.
#[derive(Default)]
struct Converter {
    previous: u32,
    /// The time of the next result after the previous word. One word has the length `to`.
    time: u32,
}

impl Converter {
    fn convert(&mut self, word: u32, from: u32, to: u32, mut push: impl FnMut(u32)) {
        while self.time < to {
            let (time, length) = (i64::from(self.time), i64::from(to));
            push(change(self.previous, word, |old, new| {
                let step = i64::from(new - old) * time / length;
                old + step as i32
            }));
            self.time += from;
        }
        self.time -= to;
        self.previous = word;
    }
}

fn push(words: &mut Vec<u32>, word: u32) {
    if words.len() < LARGEST_SOUND {
        words.push(word);
    }
}

fn add(first: u32, second: u32) -> u32 {
    change(first, second, |first, second| first + second)
}

fn change_volume(word: u32, volume: u32) -> u32 {
    if volume == START_VOLUME {
        return word;
    }
    change(word, 0, |sample, _| sample * volume as i32 / FULL_VOLUME)
}

/// Calculates each half of a word. A result that is too large becomes the limit.
fn change(first: u32, second: u32, calculate: impl Fn(i32, i32) -> i32) -> u32 {
    let half = |shift: u32| {
        let [first, second] = [first, second].map(|word| i32::from((word >> shift) as i16));
        let result = calculate(first, second).clamp(i16::MIN.into(), i16::MAX.into());
        u32::from(result as u16) << shift
    };
    half(16) | half(0)
}
