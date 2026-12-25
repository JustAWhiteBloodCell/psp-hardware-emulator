//! See docs/design.md#saved-states

use super::{MEMORY_WORDS, Phase, ProgramUnit, UNKNOWN_MODE, execution::PORT_A_SIZE};
use crate::{
    memory_stick::{packet::Packet, transfer::Transfer},
    saved_state::{Section, StateError, Value},
};

impl Value for ProgramUnit {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            memory,
            position,
            unknown_mode,
            phase,
            result,
            has_interrupt,
            counters,
            port_a,
            received,
            compare_value,
            is_equal,
        } = self;
        section.value(memory)?;
        section.value(position)?;
        let is_inside = *position <= MEMORY_WORDS as u32;
        section.check(is_inside, "the program position")?;
        section.value(unknown_mode)?;
        let is_known = *unknown_mode & !UNKNOWN_MODE == 0;
        section.check(is_known, "the program control bits")?;
        section.value(phase)?;
        section.value(result)?;
        section.value(has_interrupt)?;
        section.value(counters)?;
        section.list(port_a, PORT_A_SIZE)?;
        section.value(received)?;
        section.value(compare_value)?;
        section.value(is_equal)
    }
}

impl Value for Phase {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let (mut port_a, mut port_b) = match std::mem::replace(self, Self::Idle) {
            Self::Idle => (None, None),
            Self::PortA(packet) => (Some(packet.register()), None),
            Self::PortB(transfer) => (None, Some(transfer)),
        };
        section.value(&mut port_a)?;
        Transfer::state(&mut port_b, section)?;
        let port_a = port_a.map(Packet::parse).transpose();
        section.check(port_a.is_ok(), "the packet of port A")?;
        let port_a = port_a.unwrap_or_default();
        let has_one = port_a.is_none() || port_b.is_none();
        section.check(has_one, "one packet of a program")?;
        *self = match (port_a, port_b) {
            (Some(packet), _) => Self::PortA(packet),
            (None, Some(transfer)) => Self::PortB(transfer),
            (None, None) => Self::Idle,
        };
        Ok(())
    }
}
