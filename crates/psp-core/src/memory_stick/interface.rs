//! Sends one packet at a time. See docs/hardware/memory-stick.md#packets.

use super::{
    link::{Answer, Link},
    packet::{Code, Packet},
    transfer::Transfer,
    unsupported,
};
use crate::{
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

/// The driver waits for this bit, but we do not know its function.
const UNKNOWN_READY: u32 = 1 << 5;
const NO_ANSWER: u32 = 1 << 8;
const READY: u32 = 1 << 12;
/// The enable bit of the DMA request register.
const USES_DMA: u32 = 1 << 16;
const MOVES_DATA: u32 = 1 << 14;

#[derive(Default)]
pub(super) struct Interface {
    /// The packet that is not complete, and its data in the FIFO.
    transfer: Option<Transfer>,
    has_answer_error: bool,
    /// The interrupt, without the bit that enables it.
    has_interrupt: bool,
    /// The packet that can use DMA for its data.
    dma_packet: Option<Code>,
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

    pub(super) fn is_busy(&self) -> bool {
        self.transfer.is_some()
    }

    /// Keeps the error of a packet that a program sent.
    pub(super) fn set_answer(&mut self, answer: Answer) {
        self.has_answer_error = answer == Answer::None;
    }

    /// Bit N selects the packet with the code N.
    pub(super) fn set_dma_packet(&mut self, value: u32) -> Result<(), Fault> {
        self.dma_packet = if value == 0 {
            None
        } else {
            let code = Code::from_number(value.trailing_zeros());
            let known = code.filter(|code| value == USES_DMA | 1 << code.number());
            Some(known.ok_or(unsupported("the DMA request", value))?)
        };
        Ok(())
    }

    pub(super) fn requests_dma(&self) -> bool {
        let code = self
            .transfer
            .as_ref()
            .map(|transfer| transfer.packet().code);
        code.is_some() && code == self.dma_packet
    }

    pub(super) fn has_interrupt(&self) -> bool {
        self.has_interrupt
    }

    pub(super) fn clear_interrupt(&mut self) {
        self.has_interrupt = false;
    }

    /// Starts a packet. The value has the format of the packet register.
    pub(super) fn start(&mut self, value: u32, mut link: Link<'_>) -> Result<(), Fault> {
        if self.transfer.is_some() {
            return Err(unsupported("a packet during the packet", value));
        }
        let packet = Packet::parse(value)?;
        let transfer = if packet.code.is_from_stick() {
            let Some(data) = link.receive(packet)? else {
                self.end(Answer::None);
                return Ok(());
            };
            Transfer::from_stick(packet, data)
        } else {
            Transfer::to_stick(packet)
        };
        self.has_answer_error = false;
        self.transfer = Some(transfer);
        Ok(())
    }

    /// Takes a word from the CPU. The first byte of the packet is in bits 0 to 7.
    pub(super) fn receive(&mut self, word: u32, mut link: Link<'_>) -> Result<(), Fault> {
        let transfer = self
            .transfer
            .as_mut()
            .filter(|transfer| !transfer.packet().code.is_from_stick())
            .ok_or(unsupported("data without a packet", word))?;
        if let Some(data) = transfer.push(word) {
            let answer = link.send(transfer.packet(), &data)?;
            self.end(answer);
        }
        Ok(())
    }

    /// The next word for the CPU, if a packet from the stick has one.
    pub(super) fn send(&mut self) -> Option<u32> {
        let transfer = self
            .transfer
            .as_mut()
            .filter(|transfer| transfer.packet().code.is_from_stick())?;
        let word = transfer.pop();
        if transfer.is_empty() {
            self.end(Answer::Correct);
        }
        word
    }

    fn end(&mut self, answer: Answer) {
        self.transfer = None;
        self.set_answer(answer);
        self.has_interrupt = true;
    }
}

impl Value for Interface {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            transfer,
            has_answer_error,
            has_interrupt,
            dma_packet,
        } = self;
        section.value(has_answer_error)?;
        section.value(has_interrupt)?;
        let mut number = dma_packet.map(Code::number);
        section.value(&mut number)?;
        *dma_packet = number.and_then(Code::from_number);
        section.check(
            dma_packet.is_some() == number.is_some(),
            "the packet for DMA",
        )?;
        Transfer::state(transfer, section)
    }
}
