//! Runs a program until it stops or waits for data. See docs/hardware/memory-stick.md#emulation.

use super::{
    Phase, ProgramUnit,
    instruction::{Condition, Decoder, Event, Instruction},
};
use crate::{
    fault::Fault,
    memory_stick::{
        interface::Interface,
        link::{Answer, Link},
        packet::Packet,
        transfer::Transfer,
        unsupported,
    },
};

/// The bits of the result register.
const STOPPED: u32 = 1 << 6;
const PACKET_ERROR: u32 = 1 << 7;

/// The bits of the status that a program can compare.
const INTERRUPT_BITS: u32 = 0xF;
/// A command has seven bytes. The limit is a guess.
pub(super) const PORT_A_SIZE: usize = 8;
/// A program that runs more instructions without a stop or a wait has no end.
const INSTRUCTION_LIMIT: u32 = 0x1_0000;

/// What a program does after an instruction.
pub(super) enum Next {
    Instruction,
    /// A packet is complete.
    Packet(Answer),
    WaitForData(Phase),
    /// The value is the result register.
    Stop(u32),
}

impl ProgramUnit {
    pub(in crate::memory_stick) fn write_port_a(
        &mut self,
        value: u8,
        interface: &mut Interface,
        mut link: Link<'_>,
    ) -> Result<(), Fault> {
        if self.port_a.len() == PORT_A_SIZE {
            return Err(unsupported("more bytes in port A", value.into()));
        }
        self.port_a.push(value);
        match self.phase {
            Phase::PortA(packet) => {
                let next = self.send_port_a(packet, &mut link)?;
                self.run(next, interface, link)
            }
            Phase::Idle | Phase::PortB(_) => Ok(()),
        }
    }

    pub(in crate::memory_stick) fn write_port_b(
        &mut self,
        word: u32,
        interface: &mut Interface,
        mut link: Link<'_>,
    ) -> Result<(), Fault> {
        let transfer = self
            .port_b()
            .filter(|transfer| !transfer.packet().code.is_from_stick())
            .ok_or(unsupported("data without a program that needs it", word))?;
        let Some(data) = transfer.push(word) else {
            return Ok(());
        };
        let answer = link.send(transfer.packet(), &data)?;
        self.run(Next::Packet(answer), interface, link)
    }

    /// The next word, if a packet from the stick has one.
    pub(in crate::memory_stick) fn read_port_b(
        &mut self,
        interface: &mut Interface,
        link: Link<'_>,
    ) -> Result<Option<u32>, Fault> {
        let transfer = self
            .port_b()
            .filter(|transfer| transfer.packet().code.is_from_stick());
        let Some(transfer) = transfer else {
            return Ok(None);
        };
        let word = transfer.pop();
        if transfer.is_empty() {
            self.run(Next::Packet(Answer::Correct), interface, link)?;
        }
        Ok(word)
    }

    fn port_b(&mut self) -> Option<&mut Transfer> {
        match &mut self.phase {
            Phase::PortB(transfer) => Some(transfer),
            Phase::Idle | Phase::PortA(_) => None,
        }
    }

    pub(super) fn run(
        &mut self,
        mut next: Next,
        interface: &mut Interface,
        mut link: Link<'_>,
    ) -> Result<(), Fault> {
        self.phase = Phase::Idle;
        for _ in 0..INSTRUCTION_LIMIT {
            match next {
                Next::Instruction => {}
                Next::Packet(answer) => {
                    interface.set_answer(answer);
                    if answer == Answer::None {
                        self.stop(PACKET_ERROR);
                        return Ok(());
                    }
                }
                Next::WaitForData(phase) => {
                    self.phase = phase;
                    return Ok(());
                }
                Next::Stop(result) => {
                    self.stop(result);
                    return Ok(());
                }
            }
            next = self.execute(&mut link)?;
        }
        Err(unsupported("a program without an end at", self.address()))
    }

    fn stop(&mut self, result: u32) {
        self.result = result;
        self.has_interrupt = true;
    }

    fn execute(&mut self, link: &mut Link<'_>) -> Result<Next, Fault> {
        let mut decoder = Decoder {
            memory: &self.memory,
            position: self.position,
        };
        let instruction = decoder.decode()?;
        self.position = decoder.position;
        match instruction {
            Instruction::SendImmediate(packet, data) => link.send(packet, &data).map(Next::Packet),
            Instruction::ReceiveByte(packet) => self.receive_byte(packet, link),
            Instruction::SendPortA(packet) => self.send_port_a(packet, link),
            Instruction::UsePortB(packet) => start_port_b(packet, link),
            Instruction::Wait(event) => self.wait(event, link),
            Instruction::Compare { wait, value, mask } => {
                if let Some(event) = wait {
                    self.wait(event, link)?;
                }
                self.is_equal = self.compare_value | mask == value | mask;
                Ok(Next::Instruction)
            }
            Instruction::Count {
                counter,
                step,
                value,
            } => {
                let count = &mut self.counters[counter];
                *count = count.wrapping_add(step);
                self.is_equal = *count == value;
                Ok(Next::Instruction)
            }
            Instruction::Jump(condition, target) => {
                if self.is_true(condition) {
                    self.position = target;
                }
                Ok(Next::Instruction)
            }
            Instruction::TimeLimit => Ok(Next::Instruction),
            Instruction::Stop(result) => Ok(Next::Stop(STOPPED | u32::from(result))),
        }
    }

    fn is_true(&self, condition: Condition) -> bool {
        match condition {
            Condition::Equal => self.is_equal,
            Condition::NotEqual => !self.is_equal,
            Condition::Always => true,
        }
    }

    fn receive_byte(&mut self, packet: Packet, link: &mut Link<'_>) -> Result<Next, Fault> {
        let Some(data) = link.receive(packet)? else {
            return Ok(Next::Packet(Answer::None));
        };
        // The decoder permits only packets of one byte.
        self.received = data.first().copied().unwrap_or(0);
        Ok(Next::Packet(Answer::Correct))
    }

    /// Sends the packet if port A has all its bytes.
    fn send_port_a(&mut self, packet: Packet, link: &mut Link<'_>) -> Result<Next, Fault> {
        if self.port_a.len() < packet.size {
            return Ok(Next::WaitForData(Phase::PortA(packet)));
        }
        let rest = self.port_a.split_off(packet.size);
        let data = std::mem::replace(&mut self.port_a, rest);
        link.send(packet, &data).map(Next::Packet)
    }

    /// Each packet and command is complete immediately, so there is never a real wait.
    fn wait(&mut self, event: Event, link: &Link<'_>) -> Result<Next, Fault> {
        match event {
            Event::PacketEnd => {
                self.compare_value = self.compare_value & 0xFF | u16::from(self.received) << 8;
            }
            Event::Interrupt => {
                let bits = link.status() & INTERRUPT_BITS;
                if bits == 0 {
                    return Err(unsupported("a wait for an INT that does not come", bits));
                }
                self.compare_value = self.compare_value & 0xFF00 | bits as u16;
            }
        }
        Ok(Next::Instruction)
    }
}

fn start_port_b(packet: Packet, link: &mut Link<'_>) -> Result<Next, Fault> {
    let transfer = if packet.code.is_from_stick() {
        let Some(data) = link.receive(packet)? else {
            return Ok(Next::Packet(Answer::None));
        };
        Transfer::from_stick(packet, data)
    } else {
        Transfer::to_stick(packet)
    };
    Ok(Next::WaitForData(Phase::PortB(transfer)))
}
