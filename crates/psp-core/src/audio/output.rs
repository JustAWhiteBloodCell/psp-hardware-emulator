//! The queue of one output, and the time of its words. See docs/hardware/audio.md#emulation

use crate::{
    rate::Rate,
    saved_state::{Section, StateError, Value},
};

/// The driver writes this number of words before the start.
const QUEUE_SIZE: u32 = 24;
const TIMER_HZ: u32 = 48_000_000;

/// The output is empty and has no rate at the start.
#[derive(Default)]
pub(super) struct Output {
    queued_words: u32,
    rate: Rate,
}

impl Output {
    pub(super) fn has_space(&self) -> bool {
        self.queued_words < QUEUE_SIZE
    }

    pub(super) fn queued_words(&self) -> u32 {
        self.queued_words
    }

    /// The queue must have space.
    pub(super) fn add_word(&mut self) {
        self.queued_words += 1;
    }

    pub(super) fn clear(&mut self) {
        self.queued_words = 0;
    }

    /// An equal rate keeps the time in the current word.
    pub(super) fn set_rate(&mut self, words_per_second: u32) {
        if self.rate.multiplier != words_per_second {
            self.rate = Rate::new(words_per_second, TIMER_HZ);
        }
    }

    /// The output needs a word that is not there, or its full queue can request data again.
    pub(super) fn cycles_to_event(&self, requests_data: bool) -> Option<u64> {
        let words = if requests_data && !self.has_space() {
            1
        } else {
            self.queued_words + 1
        };
        self.rate.cpu_cycles_until(words.into())
    }

    /// Uses the words of this time. The result is the number of words that were not there.
    pub(super) fn advance(&mut self, cycles: u32) -> u64 {
        let words = self.rate.cycles(cycles);
        let absent = words.saturating_sub(self.queued_words.into());
        self.queued_words -= (words - absent) as u32;
        absent
    }
}

impl Value for Output {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { queued_words, rate } = self;
        section.value(queued_words)?;
        section.check(*queued_words <= QUEUE_SIZE, "the words in the queue")?;
        section.value(rate)
    }
}
