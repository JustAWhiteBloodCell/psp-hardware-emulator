//! The data of one packet, which goes through a register in words.

use super::packet::Packet;
use crate::saved_state::{Section, StateError};

const WORD: usize = 4;

/// A packet that is not complete.
pub(super) struct Transfer {
    packet: Packet,
    /// The words that already came for the stick. For a packet from the stick, these are the
    /// words that nobody read yet, and the next one is the last one of the list.
    words: Vec<u32>,
}

impl Transfer {
    pub(super) fn to_stick(packet: Packet) -> Self {
        Self {
            packet,
            words: Vec::new(),
        }
    }

    /// The bytes after the end of the data are 0.
    pub(super) fn from_stick(packet: Packet, mut data: Vec<u8>) -> Self {
        data.resize(packet.fifo_words() * WORD, 0);
        let (words, _) = data.as_chunks();
        let words = words.iter().map(|word| u32::from_le_bytes(*word));
        Self {
            packet,
            words: words.rev().collect(),
        }
    }

    pub(super) fn packet(&self) -> Packet {
        self.packet
    }

    /// Adds a word for the stick. Gives the data after the last word.
    pub(super) fn push(&mut self, word: u32) -> Option<Vec<u8>> {
        self.words.push(word);
        (self.words.len() >= self.packet.fifo_words()).then(|| {
            let bytes = self.words.iter().flat_map(|word| word.to_le_bytes());
            bytes.take(self.packet.size).collect()
        })
    }

    /// The next word from the stick.
    pub(super) fn pop(&mut self) -> Option<u32> {
        self.words.pop()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// The numbers of words that are possible between two accesses.
    fn has_correct_size(&self) -> bool {
        let count = self.words.len();
        let limit = self.packet.fifo_words();
        if self.packet.code.is_from_stick() {
            (1..=limit).contains(&count)
        } else {
            count < limit
        }
    }

    /// Saves or loads a transfer, if there is one.
    pub(super) fn state(
        transfer: &mut Option<Self>,
        section: &mut Section<'_>,
    ) -> Result<(), StateError> {
        let old = transfer.take();
        let mut register = old.as_ref().map(|old| old.packet.register());
        section.value(&mut register)?;
        let Some(register) = register else {
            return Ok(());
        };
        let packet = Packet::parse(register);
        section.check(packet.is_ok(), "the packet")?;
        let Ok(packet) = packet else {
            return Ok(());
        };
        let mut words = old.map_or(Vec::new(), |Self { packet: _, words }| words);
        section.list(&mut words, packet.fifo_words())?;
        let loaded = Self { packet, words };
        section.check(loaded.has_correct_size(), "the data of a packet")?;
        *transfer = Some(loaded);
        Ok(())
    }
}
