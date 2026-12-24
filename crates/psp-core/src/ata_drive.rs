//! The ATAPI drive for UMD discs, with no disc. See docs/hardware/umd.md#ata-drive.

use crate::{
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
    warning::{Warning, Warnings},
};

const DEVICE: &str = "ATA drive";

const DATA: u32 = 0x00;
const ERROR: u32 = 0x01;
const REASON: u32 = 0x02;
const DRIVE: u32 = 0x06;
const COMMAND: u32 = 0x07;
/// A read gives the status, and a write controls the drive.
const ALTERNATE_STATUS: u32 = 0x0E;
const DEVICE_CONTROL: u32 = ALTERNATE_STATUS;

/// The registers 2 to 6 of an ATAPI drive after a reset. The last one selects drive 0.
const SIGNATURE: [u32; 5] = [0x01, 0x01, 0x14, 0xEB, 0x00];
/// The only value that the driver writes to each register.
const KNOWN: [(u32, u32); 8] = [
    (ERROR, 0x00),
    (0x02, 0x00),
    (0x03, 0x00),
    (0x04, 0x00),
    (0x05, 0x40),
    (DRIVE, 0x00),
    (COMMAND, 0xA0),
    (0x08, 0x00),
];

/// See docs/hardware/umd.md#software-reset
const SOFTWARE_RESET: u32 = 1 << 2;
const END_OF_RESET: u32 = 0;
/// The interrupt of the drive is off.
const POLLING: u32 = 0x0A;

const READY: u32 = 1 << 6;
const HAS_ERROR: u32 = 1 << 0;
const HAS_TRANSFER: u32 = 1 << 3;
/// The data is a packet, or there is no more data.
const IS_COMMAND: u32 = 1 << 0;
/// The drive sends, and does not receive.
const TO_CPU: u32 = 1 << 1;

const PACKET_SIZE: usize = 12;
const TEST_UNIT_READY: [u8; PACKET_SIZE] = [0; PACKET_SIZE];
const REQUEST_SENSE: [u8; PACKET_SIZE] = with_length(0x03, SENSE_SIZE);
const INQUIRY: [u8; PACKET_SIZE] = with_length(0x12, INQUIRY_SIZE);
const SENSE_SIZE: usize = 18;
const INQUIRY_SIZE: usize = 56;
const OPTICAL_DRIVE: u8 = 5;

const fn with_length(command: u8, length: usize) -> [u8; PACKET_SIZE] {
    [command, 0, 0, 0, length as u8, 0, 0, 0, 0, 0, 0, 0]
}

/// The reason for the last error. See docs/hardware/umd.md#errors
#[derive(Clone, Copy, PartialEq)]
struct Sense {
    key: u8,
    code: u8,
}

impl Sense {
    const NO_ERROR: Self = Self { key: 0, code: 0 };
    const NO_DISC: Self = Self { key: 2, code: 0x3A };

    fn answer(self) -> Vec<u8> {
        let mut bytes = vec![0; SENSE_SIZE];
        bytes[0] = 0x70;
        bytes[2] = self.key;
        bytes[7] = 10;
        bytes[12] = self.code;
        bytes
    }
}

enum Phase {
    AfterReset,
    Packet {
        bytes: [u8; PACKET_SIZE],
        received: usize,
    },
    Answer {
        bytes: Vec<u8>,
        sent: usize,
    },
    Complete,
}

pub struct AtaDrive {
    phase: Phase,
    sense: Sense,
    warnings: Warnings,
}

impl Default for AtaDrive {
    fn default() -> Self {
        Self {
            phase: Phase::AfterReset,
            sense: Sense::NO_ERROR,
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl AtaDrive {
    fn read_register(&self, offset: u32) -> Result<u32, Fault> {
        match (offset, &self.phase) {
            (COMMAND | ALTERNATE_STATUS, _) => Ok(self.status()),
            (ERROR, Phase::AfterReset) => Err(unknown_register(offset)),
            (REASON..=DRIVE, Phase::AfterReset) => Ok(SIGNATURE[(offset - REASON) as usize]),
            (ERROR, _) => Ok(u32::from(self.sense.key) << 4),
            (REASON, _) => Ok(self.reason()),
            (DRIVE, _) => Ok(0),
            _ => Err(unknown_register(offset)),
        }
    }

    fn status(&self) -> u32 {
        match self.phase {
            Phase::AfterReset => 0,
            Phase::Packet { .. } | Phase::Answer { .. } => READY | HAS_TRANSFER,
            Phase::Complete if self.sense == Sense::NO_ERROR => READY,
            Phase::Complete => READY | HAS_ERROR,
        }
    }

    fn reason(&self) -> u32 {
        match self.phase {
            Phase::AfterReset | Phase::Packet { .. } => IS_COMMAND,
            Phase::Answer { .. } => TO_CPU,
            Phase::Complete => TO_CPU | IS_COMMAND,
        }
    }

    fn control(&mut self, value: u32) -> Result<(), Fault> {
        match value {
            SOFTWARE_RESET => {
                self.phase = Phase::AfterReset;
                self.sense = Sense::NO_ERROR;
            }
            END_OF_RESET | POLLING => {}
            _ => return Err(unsupported("the register value", value)),
        }
        Ok(())
    }

    fn write_register(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        if offset == DEVICE_CONTROL {
            return self.control(value);
        }
        let (_, known) = KNOWN
            .iter()
            .find(|(register, _)| *register == offset)
            .ok_or(unknown_register(offset))?;
        if value != *known {
            return Err(unsupported("the register value", value));
        }
        if offset == COMMAND {
            if self.status() & HAS_TRANSFER != 0 {
                return Err(unsupported("a command during a packet", value));
            }
            self.phase = Phase::Packet {
                bytes: [0; PACKET_SIZE],
                received: 0,
            };
        }
        Ok(())
    }

    fn receive(&mut self, value: u32) -> Result<(), Fault> {
        let Phase::Packet { bytes, received } = &mut self.phase else {
            return Err(unknown_register(DATA));
        };
        bytes[*received] = value as u8;
        bytes[*received + 1] = (value >> 8) as u8;
        *received += 2;
        if *received < PACKET_SIZE {
            return Ok(());
        }
        let packet = *bytes;
        self.run(packet)
    }

    fn run(&mut self, packet: [u8; PACKET_SIZE]) -> Result<(), Fault> {
        let command = u32::from(packet[0]);
        // The drive forgets the last error at each packet, but this one asks for it.
        let last = std::mem::replace(&mut self.sense, Sense::NO_ERROR);
        match packet {
            TEST_UNIT_READY => {
                self.sense = Sense::NO_DISC;
                self.phase = Phase::Complete;
            }
            REQUEST_SENSE => self.answer(last.answer()),
            INQUIRY => {
                self.warnings.add("invented the answer to packet", command);
                let mut bytes = vec![0; INQUIRY_SIZE];
                bytes[0] = OPTICAL_DRIVE;
                self.answer(bytes);
            }
            _ => return Err(unsupported("the packet", command)),
        }
        Ok(())
    }

    fn answer(&mut self, bytes: Vec<u8>) {
        self.phase = Phase::Answer { bytes, sent: 0 };
    }

    fn send(&mut self) -> Result<u32, Fault> {
        let Phase::Answer { bytes, sent } = &mut self.phase else {
            return Err(unknown_register(DATA));
        };
        let value = u32::from(bytes[*sent]) | u32::from(bytes[*sent + 1]) << 8;
        *sent += 2;
        if *sent == bytes.len() {
            self.phase = Phase::Complete;
        }
        Ok(value)
    }
}

/// All registers have 8 bits, but the data has 16.
impl Device for AtaDrive {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Err(unknown_register(offset))
    }

    fn read_narrow(&mut self, offset: u32, width: Narrow) -> Option<Result<u32, Fault>> {
        match (width, offset) {
            (Narrow::Bits8, _) => Some(self.read_register(offset)),
            (Narrow::Bits16, DATA) => Some(self.send()),
            (Narrow::Bits16, _) => None,
        }
    }

    fn write_narrow(
        &mut self,
        offset: u32,
        width: Narrow,
        value: u32,
        _: &mut Memory,
    ) -> Option<Result<(), Fault>> {
        match (width, offset) {
            (Narrow::Bits8, _) => Some(self.write_register(offset, value)),
            (Narrow::Bits16, DATA) => Some(self.receive(value)),
            (Narrow::Bits16, _) => None,
        }
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
