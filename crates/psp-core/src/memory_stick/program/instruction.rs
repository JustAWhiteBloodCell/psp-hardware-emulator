//! The instructions of a program. See docs/hardware/memory-stick.md#instructions.

use super::{super::unsupported, Memory};
use crate::{fault::Fault, memory_stick::packet::Packet};

/// The packet then has its data at a port. The packet register has no such bit.
const THROUGH_PORT: u16 = 1 << 10;
/// Bits 13 to 15 of a word that sends a packet.
const PACKET_CLASS: u16 = 0b001;
/// Bits 8 and 9 of this word.
const NO_PORT: u16 = 0;
const PORT: u16 = 3;
/// Bits 0 to 7 of this word. We do not know the function of bits 0 to 2 and 5.
const PORT_B: u16 = 1 << 7;
const KNOWN_LOW_BITS: [u16; 3] = [0x21, 0x22, 0x24];

#[derive(Clone, Copy)]
pub(super) enum Event {
    PacketEnd,
    Interrupt,
}

#[derive(Clone, Copy)]
pub(super) enum Condition {
    Equal,
    NotEqual,
    Always,
}

pub(super) enum Instruction {
    /// Sends the data that is in the program.
    SendImmediate(Packet, Vec<u8>),
    /// Receives one byte for a compare.
    ReceiveByte(Packet),
    SendPortA(Packet),
    /// Moves the data in the direction of the packet.
    UsePortB(Packet),
    Wait(Event),
    /// A bit that is 1 in the mask has no effect.
    Compare {
        wait: Option<Event>,
        value: u16,
        mask: u16,
    },
    /// Adds the step to the counter, and compares it with the value.
    Count {
        counter: usize,
        step: u16,
        value: u16,
    },
    /// The target can be outside of the memory.
    Jump(Condition, u32),
    /// We do not know its function.
    TimeLimit,
    Stop(u8),
}

/// Reads the words of one instruction.
pub(super) struct Decoder<'a> {
    pub(super) memory: &'a Memory,
    pub(super) position: u32,
}

impl Decoder<'_> {
    fn next(&mut self) -> Result<u16, Fault> {
        let word = self.memory.get(self.position as usize).copied();
        let word = word.ok_or(unsupported("the program position", self.position))?;
        self.position += 1;
        Ok(word)
    }

    pub(super) fn decode(&mut self) -> Result<Instruction, Fault> {
        let start = self.position;
        let word = self.next()?;
        let low = word & 0xFF;
        Ok(match word {
            0x0000..=0x000F => Instruction::Stop(low as u8),
            0x0300..=0x03FF => Instruction::TimeLimit,
            0x41B4 => Instruction::Wait(Event::PacketEnd),
            0x8800 | 0x8900 => self.compare(None)?,
            0x88B4 => self.compare(Some(Event::PacketEnd))?,
            0x89B8 => self.compare(Some(Event::Interrupt))?,
            0x8460 => self.count(0, 1_u16.wrapping_neg())?,
            0x8560 => self.count(1, 1_u16.wrapping_neg())?,
            0x8640 => self.count(2, 1)?,
            0xA080..=0xA0FF => jump(Condition::Equal, start, low),
            0xA180..=0xA1FF => jump(Condition::NotEqual, start, low),
            0xA280..=0xA2FF => jump(Condition::Always, start, low),
            _ if word >> 13 == PACKET_CLASS => self.packet(word)?,
            _ => return Err(unknown(word)),
        })
    }

    fn compare(&mut self, wait: Option<Event>) -> Result<Instruction, Fault> {
        Ok(Instruction::Compare {
            wait,
            value: self.next()?,
            mask: self.next()?,
        })
    }

    fn count(&mut self, counter: usize, step: u16) -> Result<Instruction, Fault> {
        Ok(Instruction::Count {
            counter,
            step,
            value: self.next()?,
        })
    }

    fn packet(&mut self, word: u16) -> Result<Instruction, Fault> {
        let following = word >> 10 & 0b111;
        let source = word >> 8 & 0b11;
        if following == 0 || !KNOWN_LOW_BITS.contains(&(word & 0xFF & !PORT_B)) {
            return Err(unknown(word));
        }
        let register = self.next()?;
        let packet = Packet::parse((register & !THROUGH_PORT).into())?;
        let mut data = Vec::new();
        for _ in 1..following {
            data.extend(self.next()?.to_be_bytes());
        }
        let is_from_stick = packet.code.is_from_stick();
        match (source, register & THROUGH_PORT != 0) {
            (NO_PORT, false) if is_from_stick && packet.size == 1 && data.is_empty() => {
                Ok(Instruction::ReceiveByte(packet))
            }
            (NO_PORT, false) if !is_from_stick && data.len() == packet.size.next_multiple_of(2) => {
                data.truncate(packet.size);
                Ok(Instruction::SendImmediate(packet, data))
            }
            (PORT, true) if data.is_empty() => port_packet(word, packet),
            _ => Err(unknown(word)),
        }
    }
}

fn port_packet(word: u16, packet: Packet) -> Result<Instruction, Fault> {
    if word & PORT_B == 0 {
        if packet.code.is_from_stick() {
            Err(unknown(word))
        } else {
            Ok(Instruction::SendPortA(packet))
        }
    } else if packet.has_full_units() {
        Ok(Instruction::UsePortB(packet))
    } else {
        Err(unknown(word))
    }
}

/// The offset has seven bits with a sign.
fn jump(condition: Condition, start: u32, low: u16) -> Instruction {
    let offset = i32::from((low << 9).cast_signed() >> 9);
    Instruction::Jump(condition, start.wrapping_add_signed(offset))
}

fn unknown(word: u16) -> Fault {
    unsupported("the program word", word.into())
}
