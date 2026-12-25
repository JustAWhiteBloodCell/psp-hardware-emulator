//! A Memory Stick PRO. See docs/hardware/memory-stick-media.md.

use super::{
    command::{COMPLETE, Commands},
    link::Mode,
    packet::{Code, Packet},
    storage::{SECTOR_SIZE, Storage},
    unsupported,
};
use crate::{
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

/// The driver reads it together with the other registers, but it does not use the value.
const RESERVED: u32 = 0x00;
const INTERRUPT: u32 = 0x01;
const STATUS_0: u32 = 0x02;
const STATUS_1: u32 = 0x03;
const TYPE: u32 = 0x04;
const INTERFACE_MODE: u32 = 0x05;
const CATEGORY: u32 = 0x06;
const CLASS: u32 = 0x07;
/// The first register that the host can write.
const SYSTEM: u32 = 0x10;

const MEMORY_STICK_PRO: u8 = 1;
/// See docs/hardware/memory-stick-media.md#emulation
const INVENTED_INTERFACE_MODE: u8 = 1;
const STORAGE: u8 = 0;
const CLASS_FOR_WRITES: u8 = 0;

const SERIAL: u8 = 0x80;
const PARALLEL: u8 = 0x00;
const FIRST_PARAMETERS: [u8; 8] = [SERIAL, 0, 0, 0, 0, 0, 0, 0];

/// The bits of status 0.
const PROTECTED: u8 = 1 << 0;
const SLEEPS: u8 = 1 << 1;

/// The registers of the next read or write.
#[derive(Clone, Copy, Default)]
struct Window {
    first: u8,
    size: u8,
}

pub struct Stick {
    read: Window,
    write: Window,
    /// The registers from `SYSTEM`: the mode, and the parameters of a command.
    parameters: [u8; 8],
    interrupt: u8,
    commands: Commands,
}

impl Stick {
    /// The stick just got power.
    pub fn new(storage: Box<dyn Storage>) -> Self {
        Self {
            read: Window::default(),
            write: Window::default(),
            parameters: FIRST_PARAMETERS,
            interrupt: COMPLETE,
            commands: Commands::new(storage),
        }
    }
}

impl Stick {
    /// The stick lost its power.
    pub(super) fn reset(&mut self) {
        let Self {
            read,
            write,
            parameters,
            interrupt,
            commands,
        } = self;
        *read = Window::default();
        *write = Window::default();
        *parameters = FIRST_PARAMETERS;
        *interrupt = COMPLETE;
        commands.reset();
    }

    pub(super) fn mode(&self) -> Mode {
        if self.parameters[0] == PARALLEL {
            Mode::Parallel
        } else {
            Mode::Serial
        }
    }

    /// The INT register.
    pub(super) fn interrupt(&self) -> u8 {
        self.interrupt
    }

    /// The data of a packet from the stick.
    pub(super) fn answer(&mut self, packet: Packet) -> Result<Vec<u8>, Fault> {
        match packet.code {
            Code::ReadRegisters => {
                check_size(packet.size, self.read.size.into())?;
                self.read.registers().map(|at| self.read(at)).collect()
            }
            Code::GetInterrupt => {
                check_size(packet.size, 1)?;
                Ok(vec![self.interrupt])
            }
            Code::ReadLongData => {
                check_size(packet.size, SECTOR_SIZE)?;
                let sector = self.commands.send_sector()?;
                let (data, interrupt) = sector.ok_or(no_command(packet))?;
                self.interrupt = interrupt;
                Ok(data)
            }
            Code::ReadMagicGateStatus
            | Code::ReadShortData
            | Code::SelectRegisters
            | Code::SetLongCommand
            | Code::WriteRegisters
            | Code::WriteShortData
            | Code::WriteLongData
            | Code::SetCommand => Err(unknown_packet(packet)),
        }
    }

    /// The data of a packet to the stick. The number of bytes is the size of the packet.
    pub(super) fn receive(&mut self, packet: Packet, data: &[u8]) -> Result<(), Fault> {
        match packet.code {
            Code::SelectRegisters => self.select(data),
            Code::WriteRegisters => {
                check_size(packet.size, self.write.size.into())?;
                let mut registers = self.write.registers().zip(data);
                registers.try_for_each(|(at, &value)| self.write(at, value))
            }
            Code::SetCommand => {
                let &[command] = data else {
                    return Err(incorrect_size(data.len()));
                };
                self.start(command)
            }
            Code::SetLongCommand => {
                let &[command, count_high, count_low, a, b, c, d] = data else {
                    return Err(incorrect_size(data.len()));
                };
                let [mode, .., last] = self.parameters;
                self.parameters = [mode, count_high, count_low, a, b, c, d, last];
                self.start(command)
            }
            Code::WriteLongData => {
                let sector = data.try_into().map_err(|_| incorrect_size(data.len()))?;
                let interrupt = self.commands.receive_sector(sector);
                self.interrupt = interrupt.ok_or(no_command(packet))?;
                Ok(())
            }
            Code::ReadMagicGateStatus
            | Code::ReadLongData
            | Code::ReadShortData
            | Code::ReadRegisters
            | Code::GetInterrupt
            | Code::WriteShortData => Err(unknown_packet(packet)),
        }
    }

    /// The registers have the sectors of the command.
    fn start(&mut self, command: u8) -> Result<(), Fault> {
        let [_, count_high, count_low, a, b, c, d, _] = self.parameters;
        let count = u16::from_be_bytes([count_high, count_low]);
        let first = u32::from_be_bytes([a, b, c, d]);
        self.interrupt = self.commands.start(command, count, first)?;
        Ok(())
    }

    fn select(&mut self, data: &[u8]) -> Result<(), Fault> {
        let &[read, read_size, write, write_size] = data else {
            return Err(incorrect_size(data.len()));
        };
        self.read = Window {
            first: read,
            size: read_size,
        };
        self.write = Window {
            first: write,
            size: write_size,
        };
        Ok(())
    }

    fn read(&self, at: u32) -> Result<u8, Fault> {
        match at {
            RESERVED => Ok(0),
            INTERRUPT => Ok(self.interrupt),
            STATUS_0 => Ok(self.status_0()),
            // An old stick tells about its errors here.
            STATUS_1 => Ok(0),
            TYPE => Ok(MEMORY_STICK_PRO),
            INTERFACE_MODE => Ok(INVENTED_INTERFACE_MODE),
            CATEGORY => Ok(STORAGE),
            CLASS => Ok(CLASS_FOR_WRITES),
            _ => at
                .checked_sub(SYSTEM)
                .and_then(|index| self.parameters.get(index as usize).copied())
                .ok_or(unsupported("a read of the stick register", at)),
        }
    }

    fn status_0(&self) -> u8 {
        let protection = if self.commands.is_protected() {
            PROTECTED
        } else {
            0
        };
        let sleep = if self.commands.is_asleep() { SLEEPS } else { 0 };
        protection | sleep
    }

    fn write(&mut self, at: u32, value: u8) -> Result<(), Fault> {
        if at == SYSTEM && value != SERIAL && value != PARALLEL {
            return Err(unsupported("the mode of the stick", value.into()));
        }
        let register = at
            .checked_sub(SYSTEM)
            .and_then(|index| self.parameters.get_mut(index as usize));
        *register.ok_or(unsupported("a write to the stick register", at))? = value;
        Ok(())
    }
}

impl Window {
    fn registers(self) -> impl Iterator<Item = u32> {
        let first = u32::from(self.first);
        first..first + u32::from(self.size)
    }
}

fn check_size(size: usize, expected: usize) -> Result<(), Fault> {
    if size == expected {
        Ok(())
    } else {
        Err(incorrect_size(size))
    }
}

fn incorrect_size(size: usize) -> Fault {
    unsupported("a packet with the size", size as u32)
}

fn no_command(packet: Packet) -> Fault {
    unsupported("a data packet without a command", packet.code.number())
}

fn unknown_packet(packet: Packet) -> Fault {
    unsupported("a packet to the stick with the code", packet.code.number())
}

impl Value for Stick {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            read,
            write,
            parameters,
            interrupt,
            commands,
        } = self;
        section.value(read)?;
        section.value(write)?;
        section.value(parameters)?;
        section.check(
            matches!(parameters[0], SERIAL | PARALLEL),
            "the mode of the stick",
        )?;
        section.value(interrupt)?;
        section.value(commands)
    }
}

impl Value for Window {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { first, size } = self;
        section.value(first)?;
        section.value(size)
    }
}
