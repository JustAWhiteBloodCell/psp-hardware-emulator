//! The connection between the controller and the stick.

use super::{packet::Packet, stick::Stick, unsupported};
use crate::fault::Fault;

/// A bit of the status. The INT register of the stick is not 0.
const HAS_INT: u32 = 1 << 13;

/// The data lines that a side uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Serial,
    Parallel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Correct,
    /// The stick did not answer in time.
    None,
}

/// The controller makes one for each access.
pub(super) struct Link<'a> {
    pub(super) mode: Mode,
    pub(super) stick: Option<&'a mut Stick>,
}

impl Link<'_> {
    /// The bits of the status that come from the stick.
    pub(super) fn status(&self) -> u32 {
        let Some(stick) = &self.stick else {
            return 0;
        };
        let interrupt = stick.interrupt();
        let line = if interrupt == 0 { 0 } else { HAS_INT };
        if self.mode == Mode::Parallel && stick.mode() == Mode::Parallel {
            line | parallel_bits(interrupt)
        } else {
            line
        }
    }

    /// Sends a packet with its data to the stick.
    pub(super) fn send(&mut self, packet: Packet, data: &[u8]) -> Result<Answer, Fault> {
        let Some(stick) = self.stick_for(packet)? else {
            return Ok(Answer::None);
        };
        stick.receive(packet, data)?;
        Ok(Answer::Correct)
    }

    /// The data of a packet from the stick. Without an answer, there is no data.
    pub(super) fn receive(&mut self, packet: Packet) -> Result<Option<Vec<u8>>, Fault> {
        self.stick_for(packet)?
            .map(|stick| stick.answer(packet))
            .transpose()
    }

    fn stick_for(&mut self, packet: Packet) -> Result<Option<&mut Stick>, Fault> {
        let stick = self.stick.as_deref_mut();
        if stick
            .as_ref()
            .is_some_and(|stick| stick.mode() != self.mode)
        {
            let what = "a packet in a different mode than the stick";
            return Err(unsupported(what, packet.register()));
        }
        Ok(stick)
    }
}

/// Bits 0 and 5 to 7 of the INT register are bits 0 to 3 of the status.
fn parallel_bits(interrupt: u8) -> u32 {
    u32::from(interrupt & 1 | interrupt >> 4 & 0b1110)
}
