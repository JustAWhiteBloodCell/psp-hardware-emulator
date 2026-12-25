//! Sends one packet at a time. See docs/hardware/memory-stick.md#packets.

use super::{packet::Packet, unsupported};
use crate::{
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

/// The driver waits for this bit, but we do not know its function.
const UNKNOWN_READY: u32 = 1 << 5;
const NO_ANSWER: u32 = 1 << 8;
const READY: u32 = 1 << 12;
const MOVES_DATA: u32 = 1 << 14;

/// A packet to the stick that does not have all its data yet.
struct Transfer {
    /// The value of the packet register.
    register: u32,
    packet: Packet,
    bytes: Vec<u8>,
}

#[derive(Default)]
pub(super) struct Interface {
    transfer: Option<Transfer>,
    has_answer_error: bool,
    /// The interrupt, without the bit that enables it.
    has_interrupt: bool,
}

impl Interface {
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

    /// A packet from the stick ends immediately, because there is no stick.
    pub(super) fn start(&mut self, register: u32) -> Result<(), Fault> {
        if self.transfer.is_some() {
            return Err(unsupported("a packet during the packet", register));
        }
        let transfer = Transfer::new(register)?;
        self.has_answer_error = false;
        if transfer.packet.code.is_from_stick() {
            self.end_without_answer();
        } else {
            self.transfer = Some(transfer);
        }
        Ok(())
    }

    /// The first byte of the packet is in bits 0 to 7.
    pub(super) fn receive(&mut self, word: u32) -> Result<(), Fault> {
        let transfer = self
            .transfer
            .as_mut()
            .ok_or(unsupported("data without a packet", word))?;
        transfer.bytes.extend(word.to_le_bytes());
        if transfer.bytes.len() >= transfer.packet.padded_size() {
            self.transfer = None;
            self.end_without_answer();
        }
        Ok(())
    }

    fn end_without_answer(&mut self) {
        self.has_answer_error = true;
        self.has_interrupt = true;
    }
}

impl Transfer {
    fn new(register: u32) -> Result<Self, Fault> {
        Ok(Self {
            register,
            packet: Packet::parse(register)?,
            bytes: Vec::new(),
        })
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
        let loaded = register.map(Transfer::new).transpose();
        section.check(loaded.is_ok(), "the packet")?;
        let bytes = transfer.take().map(|transfer| transfer.bytes);
        *transfer = loaded.unwrap_or_default();
        if let Some(transfer) = transfer {
            transfer.bytes = bytes.unwrap_or_default();
            transfer.transfer_bytes(section)?;
        }
        Ok(())
    }
}

impl Transfer {
    fn transfer_bytes(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let size = self.packet.padded_size();
        section.list(&mut self.bytes, size)?;
        let has_space = self.bytes.len() < size && self.bytes.len().is_multiple_of(4);
        let is_correct = has_space && !self.packet.code.is_from_stick();
        section.check(is_correct, "the data of the packet")
    }
}
