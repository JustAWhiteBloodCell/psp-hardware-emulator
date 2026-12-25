//! Sends one packet at a time. See docs/hardware/memory-stick.md#packets.

use super::{packet::Packet, stick::Stick, unsupported};
use crate::{
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

/// The driver waits for this bit, but we do not know its function.
const UNKNOWN_READY: u32 = 1 << 5;
const NO_ANSWER: u32 = 1 << 8;
const READY: u32 = 1 << 12;
const MOVES_DATA: u32 = 1 << 14;
const WORD: usize = 4;

/// The packet that is not complete, and its data in the FIFO.
struct Transfer {
    /// The value of the packet register.
    register: u32,
    packet: Packet,
    /// The data that the CPU wrote, or the data that it did not read yet. The last bytes are
    /// the first ones of a read.
    words: Vec<u32>,
}

#[derive(Default)]
pub(super) struct Interface {
    transfer: Option<Transfer>,
    has_answer_error: bool,
    /// The interrupt, without the bit that enables it.
    has_interrupt: bool,
}

impl Interface {
    /// The bits that do not come from the stick.
    pub(super) fn status(&self) -> u32 {
        let phase = if self.transfer.is_some() {
            MOVES_DATA
        } else {
            READY
        };
        let error = if self.has_answer_error { NO_ANSWER } else { 0 };
        UNKNOWN_READY | phase | error
    }

    pub(super) fn has_interrupt(&self) -> bool {
        self.has_interrupt
    }

    pub(super) fn clear_interrupt(&mut self) {
        self.has_interrupt = false;
    }

    /// Starts a packet. Without a stick, a packet from the stick ends immediately.
    pub(super) fn start(&mut self, register: u32, stick: Option<&Stick>) -> Result<(), Fault> {
        if self.transfer.is_some() {
            return Err(unsupported("a packet during the packet", register));
        }
        let mut transfer = Transfer::new(register)?;
        if transfer.packet.code.is_from_stick() {
            let Some(stick) = stick else {
                self.end(Answer::None);
                return Ok(());
            };
            transfer.fill(stick.answer(transfer.packet)?);
        }
        self.has_answer_error = false;
        self.transfer = Some(transfer);
        Ok(())
    }

    /// Takes a word from the CPU. The first byte of the packet is in bits 0 to 7.
    pub(super) fn receive(&mut self, word: u32, stick: Option<&mut Stick>) -> Result<(), Fault> {
        let transfer = self
            .transfer
            .as_mut()
            .filter(|transfer| !transfer.packet.code.is_from_stick())
            .ok_or(unsupported("data without a packet", word))?;
        transfer.words.push(word);
        if transfer.words.len() < transfer.packet.fifo_words() {
            return Ok(());
        }
        let (packet, bytes) = (transfer.packet, transfer.bytes());
        self.transfer = None;
        let Some(stick) = stick else {
            self.end(Answer::None);
            return Ok(());
        };
        self.end(Answer::Correct);
        stick.receive(packet, &bytes)
    }

    /// The next word for the CPU, if a packet from the stick has one.
    pub(super) fn send(&mut self) -> Option<u32> {
        let transfer = self
            .transfer
            .as_mut()
            .filter(|transfer| transfer.packet.code.is_from_stick())?;
        let word = transfer.words.pop();
        if transfer.words.is_empty() {
            self.end(Answer::Correct);
        }
        word
    }

    fn end(&mut self, answer: Answer) {
        self.transfer = None;
        self.has_answer_error = answer == Answer::None;
        self.has_interrupt = true;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Correct,
    None,
}

impl Transfer {
    fn new(register: u32) -> Result<Self, Fault> {
        Ok(Self {
            register,
            packet: Packet::parse(register)?,
            words: Vec::new(),
        })
    }

    /// Puts the data of the stick into the FIFO. The bytes after its end are 0.
    fn fill(&mut self, mut bytes: Vec<u8>) {
        bytes.resize(self.packet.fifo_words() * WORD, 0);
        let (words, _) = bytes.as_chunks();
        let words = words.iter().map(|word| u32::from_le_bytes(*word));
        self.words = words.rev().collect();
    }

    /// The data of the CPU, without the bytes after its end.
    fn bytes(&self) -> Vec<u8> {
        let bytes = self.words.iter().flat_map(|word| word.to_le_bytes());
        bytes.take(self.packet.size).collect()
    }

    fn check(&self, section: &Section<'_>) -> Result<(), StateError> {
        let count = self.words.len();
        let limit = self.packet.fifo_words();
        let is_correct = if self.packet.code.is_from_stick() {
            (1..=limit).contains(&count)
        } else {
            count < limit
        };
        section.check(is_correct, "the data of a packet")
    }
}

impl Value for Interface {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            transfer,
            has_answer_error,
            has_interrupt,
        } = self;
        section.value(has_answer_error)?;
        section.value(has_interrupt)?;
        let mut register = transfer.as_ref().map(|transfer| transfer.register);
        section.value(&mut register)?;
        let Some(register) = register else {
            *transfer = None;
            return Ok(());
        };
        let mut words = transfer.take().map_or(Vec::new(), |old| old.words);
        let loaded = Transfer::new(register);
        section.check(loaded.is_ok(), "the packet")?;
        if let Ok(mut loaded) = loaded {
            section.list(&mut words, loaded.packet.fifo_words())?;
            loaded.words = words;
            loaded.check(section)?;
            *transfer = Some(loaded);
        }
        Ok(())
    }
}
