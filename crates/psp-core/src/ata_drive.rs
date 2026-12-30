//! The ATAPI drive for UMD discs. See docs/hardware/umd.md#ata-drive.

mod saved_state;

use crate::{
    ata_packet::{
        self, AFTER_CHECK, CACHE_MODE_SIZE, CACHE_SELECT, CACHE_SENSE, DISC_CHECK, DISC_TYPE,
        DRIVE_DATA, GET_POWER, INQUIRY, MODE_SELECT, MODE_SENSE, MODE_SIZE, NEWER_DISC_CHECK,
        NEWER_MODE_SELECT, PACKET_SIZE, Packet, READ, READ_LONG_STRUCTURE, READ_STRUCTURE,
        REQUEST_SENSE, RETURN_DRIVE_DATA, SHORT_MODE_SENSE, SLEEP, Sense, TEST_UNIT_READY,
        TYPE_OF_FIRST_SECTOR,
    },
    device::{Device, Narrow},
    disc::{Disc, Region, SECTOR_SIZE, SectorError},
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    warning::{Warning, Warnings},
};

pub(crate) const DEVICE: &str = "ATA drive";

const DATA: u32 = 0x00;
const ERROR: u32 = 0x01;
const FEATURES: u32 = ERROR;
const REASON: u32 = 0x02;
const DRIVE: u32 = 0x06;
const COMMAND: u32 = 0x07;
/// A read gives the status, and a write controls the drive.
const ALTERNATE_STATUS: u32 = 0x0E;
const DEVICE_CONTROL: u32 = ALTERNATE_STATUS;

/// The registers 2 to 6 of an ATAPI drive after a reset. The last one selects drive 0.
const SIGNATURE: [u32; 5] = [0x01, 0x01, 0x14, 0xEB, 0x00];
/// The only values that the driver writes to each register.
const KNOWN: [(u32, u32); 8] = [
    (0x02, 0x00),
    (0x03, 0x00),
    (0x04, 0x00),
    (0x05, 0x40),
    (0x05, 0x80),
    (DRIVE, 0x00),
    (COMMAND, 0xA0),
    (0x08, 0x00),
];

/// The controller gets the data, and not the CPU.
const USE_DMA: u32 = 1;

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

/// Without a disc, each of these packets has an error.
const DISC_PACKETS: [Packet; 14] = [
    TEST_UNIT_READY,
    READ_STRUCTURE,
    READ_LONG_STRUCTURE,
    DISC_TYPE,
    TYPE_OF_FIRST_SECTOR,
    DISC_CHECK,
    NEWER_DISC_CHECK,
    AFTER_CHECK,
    MODE_SENSE,
    SHORT_MODE_SENSE,
    CACHE_SENSE,
    MODE_SELECT,
    NEWER_MODE_SELECT,
    CACHE_SELECT,
];

enum Phase {
    AfterReset,
    Packet {
        bytes: Packet,
        received: usize,
    },
    Answer {
        bytes: Vec<u8>,
        sent: usize,
    },
    /// The controller must get the data of the disc check.
    DiscCheck,
    /// The controller must get these sectors.
    Sectors(Vec<u8>),
    Settings {
        missing: usize,
    },
    Complete,
}

pub struct AtaDrive {
    phase: Phase,
    sense: Sense,
    uses_dma: bool,
    disc: Option<Box<dyn Disc>>,
    refuses_discs: bool,
    disc_has_power: bool,
    is_asleep: bool,
    warnings: Warnings,
}

impl Default for AtaDrive {
    fn default() -> Self {
        Self {
            phase: Phase::AfterReset,
            sense: Sense::NO_ERROR,
            uses_dma: false,
            disc: None,
            refuses_discs: false,
            disc_has_power: false,
            is_asleep: false,
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl AtaDrive {
    pub fn insert(&mut self, disc: Box<dyn Disc>) {
        self.disc = Some(disc);
    }

    /// GPIO pin 24 shows this.
    pub(crate) fn is_asleep(&self) -> bool {
        self.is_asleep
    }

    pub(crate) fn has_disc(&self) -> bool {
        self.disc.is_some()
    }

    /// The disc stays, and also its power, because syscon does not control it.
    pub(crate) fn reset(&mut self) {
        let Self {
            phase,
            sense,
            uses_dma,
            disc: _,
            refuses_discs: _,
            disc_has_power: _,
            is_asleep,
            warnings: _,
        } = self;
        *phase = Phase::AfterReset;
        *sense = Sense::NO_ERROR;
        *uses_dma = false;
        *is_asleep = false;
    }

    /// The disc stays in the drive.
    pub(crate) fn lose_power(&mut self) {
        *self = Self {
            disc: self.disc.take(),
            refuses_discs: self.refuses_discs,
            ..Self::default()
        };
    }

    /// The drive keeps the sectors that it read before. See docs/hardware/umd.md#removal
    pub fn remove(&mut self) {
        let status = self.status();
        if status & HAS_TRANSFER != 0 {
            let what = "removed the disc in a transfer, with the status";
            self.warnings.add(what, status);
        }
        self.disc = None;
    }

    /// Without power, the drive finds no disc. See docs/hardware/umd.md#disc-power
    pub fn set_disc_power(&mut self, disc_has_power: bool) {
        self.disc_has_power = disc_has_power;
    }

    /// From now on, no disc is genuine for this drive.
    pub fn refuse_discs(&mut self) {
        self.refuses_discs = true;
    }

    /// The regions of the disc, or nothing if the driver did not ask for the check.
    pub fn send_disc_check(&mut self) -> Option<Vec<Region>> {
        let (Phase::DiscCheck, Some(disc)) = (&self.phase, &self.disc) else {
            return None;
        };
        self.phase = Phase::Complete;
        Some(disc.regions())
    }

    /// The sectors of the last read, or nothing if there was no read.
    pub fn send_sectors(&mut self) -> Option<Vec<u8>> {
        let Phase::Sectors(bytes) = &mut self.phase else {
            return None;
        };
        let bytes = std::mem::take(bytes);
        self.phase = Phase::Complete;
        Some(bytes)
    }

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
            Phase::Packet { .. }
            | Phase::Answer { .. }
            | Phase::DiscCheck
            | Phase::Sectors(_)
            | Phase::Settings { .. } => READY | HAS_TRANSFER,
            Phase::Complete if self.sense == Sense::NO_ERROR => READY,
            Phase::Complete => READY | HAS_ERROR,
        }
    }

    fn reason(&self) -> u32 {
        match self.phase {
            Phase::AfterReset | Phase::Packet { .. } => IS_COMMAND,
            Phase::Answer { .. } | Phase::DiscCheck | Phase::Sectors(_) => TO_CPU,
            Phase::Settings { .. } => 0,
            Phase::Complete => TO_CPU | IS_COMMAND,
        }
    }

    fn control(&mut self, value: u32) -> Result<(), Fault> {
        match value {
            SOFTWARE_RESET => {
                self.phase = Phase::AfterReset;
                self.sense = Sense::NO_ERROR;
                self.is_asleep = false;
            }
            END_OF_RESET | POLLING => {}
            _ => return Err(unsupported("the register value", value)),
        }
        Ok(())
    }

    fn select_dma(&mut self, value: u32) -> Result<(), Fault> {
        if value & !USE_DMA != 0 {
            return Err(unsupported("the register value", value));
        }
        self.uses_dma = value == USE_DMA;
        Ok(())
    }

    fn write_register(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        if offset == DEVICE_CONTROL {
            return self.control(value);
        }
        if offset == FEATURES {
            return self.select_dma(value);
        }
        if !KNOWN.iter().any(|(register, _)| *register == offset) {
            return Err(unknown_register(offset));
        }
        if !KNOWN.contains(&(offset, value)) {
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
        match &mut self.phase {
            Phase::Packet { bytes, received } => {
                bytes[*received] = value as u8;
                bytes[*received + 1] = (value >> 8) as u8;
                *received += 2;
                if *received == PACKET_SIZE {
                    let packet = *bytes;
                    return self.run(packet);
                }
            }
            Phase::Settings { missing } => {
                *missing -= 2;
                if *missing == 0 {
                    self.phase = Phase::Complete;
                }
            }
            Phase::AfterReset
            | Phase::Answer { .. }
            | Phase::DiscCheck
            | Phase::Sectors(_)
            | Phase::Complete => {
                return Err(unknown_register(DATA));
            }
        }
        Ok(())
    }

    fn run(&mut self, packet: Packet) -> Result<(), Fault> {
        let command = u32::from(packet[0]);
        if self.is_asleep && packet != GET_POWER {
            return Err(unsupported("a packet during the sleep", command));
        }
        let needs_dma = matches!(packet, DISC_CHECK | NEWER_DISC_CHECK) || packet[0] == READ;
        match (needs_dma, self.uses_dma) {
            (true, false) => return Err(unsupported("the packet without DMA", command)),
            (false, true) => return Err(unsupported("the packet with DMA", command)),
            _ => {}
        }
        // The drive forgets the last error at each packet, but this one asks for it.
        let last = std::mem::replace(&mut self.sense, Sense::NO_ERROR);
        match packet {
            REQUEST_SENSE => self.answer(last.answer()),
            GET_POWER => self.answer(ata_packet::power(self.is_asleep)),
            SLEEP => {
                self.is_asleep = true;
                self.phase = Phase::Complete;
            }
            INQUIRY => self.invent(command, ata_packet::identity()),
            DRIVE_DATA => self.invent(command, ata_packet::drive_data()),
            RETURN_DRIVE_DATA => {
                let missing = ata_packet::DRIVE_DATA_SIZE;
                self.ignore(command, Phase::Settings { missing });
            }
            _ if packet[0] == READ => return self.read_sectors(&packet),
            _ if DISC_PACKETS.contains(&packet) => return self.run_with_disc(packet),
            _ => return Err(unsupported("the packet", command)),
        }
        Ok(())
    }

    fn run_with_disc(&mut self, packet: Packet) -> Result<(), Fault> {
        let command = u32::from(packet[0]);
        let Some(disc) = self.disc.as_ref().filter(|_| self.disc_has_power) else {
            self.fail(Sense::NO_DISC);
            return Ok(());
        };
        match packet {
            READ_STRUCTURE | READ_LONG_STRUCTURE => {
                let count = disc.sector_count();
                let answer = ata_packet::structure(&packet, count)
                    .ok_or(unsupported("the number of sectors", count))?;
                self.invent(command, answer);
            }
            DISC_TYPE => self.invent(command, ata_packet::disc_type()),
            TYPE_OF_FIRST_SECTOR => self.invent(command, ata_packet::type_of_sector()),
            MODE_SENSE | SHORT_MODE_SENSE => {
                self.invent(command, ata_packet::mode(&packet, MODE_SIZE));
            }
            CACHE_SENSE => self.invent(command, ata_packet::mode(&packet, CACHE_MODE_SIZE)),
            DISC_CHECK | NEWER_DISC_CHECK if self.refuses_discs => self.fail(Sense::NOT_GENUINE),
            DISC_CHECK | NEWER_DISC_CHECK => self.phase = Phase::DiscCheck,
            MODE_SELECT | NEWER_MODE_SELECT | CACHE_SELECT => {
                let missing = usize::from(packet[8]);
                self.ignore(command, Phase::Settings { missing });
            }
            AFTER_CHECK => self.ignore(command, Phase::Complete),
            _ => self.phase = Phase::Complete,
        }
        Ok(())
    }

    fn read_sectors(&mut self, packet: &Packet) -> Result<(), Fault> {
        let (first, count) =
            ata_packet::read_range(packet).ok_or(unsupported("the packet", READ.into()))?;
        let options = packet[1];
        if options != 0 {
            let what = "ignored the bits in byte 1 of a read:";
            self.warnings.add(what, options.into());
        }
        let Some(disc) = self.disc.as_mut().filter(|_| self.disc_has_power) else {
            self.fail(Sense::NO_DISC);
            return Ok(());
        };
        match read_from(disc.as_mut(), first, count) {
            Ok(bytes) => self.phase = Phase::Sectors(bytes),
            Err(error) => self.fail(Sense::of_sector(error)),
        }
        Ok(())
    }

    fn fail(&mut self, sense: Sense) {
        self.sense = sense;
        self.phase = Phase::Complete;
    }

    fn invent(&mut self, command: u32, answer: Vec<u8>) {
        self.warnings.add("invented the answer to packet", command);
        self.answer(answer);
    }

    fn ignore(&mut self, command: u32, next: Phase) {
        self.warnings.add("did no work for packet", command);
        self.phase = next;
    }

    fn answer(&mut self, bytes: Vec<u8>) {
        self.phase = Phase::Answer { bytes, sent: 0 };
    }

    fn send(&mut self) -> Result<u32, Fault> {
        let Phase::Answer { bytes, sent } = &mut self.phase else {
            return Err(unknown_register(DATA));
        };
        // An answer can have an odd number of bytes.
        let high = bytes.get(*sent + 1).copied().unwrap_or(0);
        let value = u32::from(bytes[*sent]) | u32::from(high) << 8;
        *sent += 2;
        if *sent >= bytes.len() {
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

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 4,
        };
        file.section(id, |section| section.value(self))
    }
}

fn read_from(disc: &mut dyn Disc, first: u32, count: u16) -> Result<Vec<u8>, SectorError> {
    let mut bytes = vec![0; usize::from(count) * SECTOR_SIZE];
    let (sectors, _) = bytes.as_chunks_mut();
    for (index, sector) in (0..).zip(sectors) {
        let number = first.checked_add(index).ok_or(SectorError::Missing)?;
        disc.read_sector(number, sector)?;
    }
    Ok(bytes)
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
