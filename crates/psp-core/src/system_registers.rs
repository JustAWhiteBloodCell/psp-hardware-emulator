//! Reset, clocks and I/O enable. See docs/hardware/sysreg.md.

mod memory_stick_connection;

use crate::{
    cpu_link::CpuLink,
    device::Device,
    fault::Fault,
    memory::Memory,
    processor::Processor,
    saved_state::{Section, SectionId, StateError, StateFile, Value},
    system_registers::memory_stick_connection::{CHANGES, MemoryStickConnection},
    warning::{Warning, Warnings},
};

pub(crate) const DEVICE: &str = "system registers";
const NMI_STATE: u32 = 0x00;
const NMI_FLAGS: u32 = 0x04;
const MEMORY_SIZE_AND_VERSION: u32 = 0x40;
const CPU_INTERRUPT: u32 = 0x44;
const CPU_SEMAPHORE: u32 = 0x48;
const RESET: u32 = 0x4C;
const BUS_CLOCK: u32 = 0x50;
const PLL_FREQUENCY: u32 = 0x68;
const MEMORY_STICK_STATE: u32 = 0x80;
const FUSE_ID_LOW: u32 = 0x90;
const FUSE_ID_HIGH: u32 = 0x94;
const FUSE_CONFIGURATION: u32 = 0x98;
const PLL_MULTIPLIER: u32 = 0xFC;

/// An invented number, and not the number of a console. See docs/hardware/sysreg.md#fuse-id
const ARTIFICIAL_FUSE_ID: u64 = 0x0000_1234_5678_9ABC;

const RESET_CPU: u32 = 1 << 1;
const RESET_MEDIA_ENGINE: u32 = 1 << 2;
const MEDIA_ENGINE_CLOCK: u32 = 1;
const PLL_CHANGE: u32 = 1 << 7;
/// The index of 222 MHz. The CPU of the emulator always has this frequency.
const PLL_222_MHZ: u32 = 3;
/// See docs/hardware/sysreg.md#pll-multiplier
const MULTIPLIER_9: u32 = 9 << 8;
const MEMORY_32_MIB: u32 = 1;
const VERSION_BITS: u32 = 0xFF00_0000;
/// See docs/hardware/sysreg.md#memory-size-and-version
const UNKNOWN_FIELD: u32 = 0xC;
const UNKNOWN_FIELD_2: u32 = 0x8;

/// A register that keeps its value. A write to a bit that is not in `bits` is a fault.
struct Stored {
    offset: u32,
    name: &'static str,
    bits: u32,
    value: u32,
}

const fn stored(offset: u32, name: &'static str, bits: u32) -> Stored {
    Stored {
        offset,
        name,
        bits,
        value: 0,
    }
}

/// What the main CPU does with the Media Engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MediaEngineState {
    Reset,
    NoClock,
    Running,
}

pub struct SystemRegisters {
    chip_version: u8,
    cpu_reset: bool,
    /// The interrupts and the semaphore between the two CPUs.
    pub link: CpuLink,
    media_engine_state: MediaEngineState,
    /// The field beside the memory size.
    unknown_field: u32,
    stored: [Stored; 13],
    memory_stick: MemoryStickConnection,
    warnings: Warnings,
}

impl SystemRegisters {
    /// The version is bits 24 to 31 of the version register.
    pub fn new(chip_version: u8) -> Self {
        Self {
            chip_version,
            cpu_reset: false,
            link: CpuLink::default(),
            media_engine_state: MediaEngineState::NoClock,
            unknown_field: 0,
            stored: [
                stored(0x3C, "the display timer bits", 0x0000_0001),
                stored(RESET, "the reset bits", 0x0000_3FFC),
                stored(BUS_CLOCK, "the bus clock bits", 0x0007_FFFF),
                stored(0x54, "the device clock 1 bits", 0x0001_1397),
                stored(0x58, "the device clock 2 bits", 0x01EF_FFFF),
                stored(0x5C, "the storage clock bits", 0x0000_003F),
                stored(0x60, "the clock select bits", 0x0077_7777),
                stored(0x64, "the SPI clock bits", 0x0077_7777),
                Stored {
                    value: PLL_222_MHZ,
                    ..stored(PLL_FREQUENCY, "the PLL bits", 0x0000_000F)
                },
                stored(0x70, "the AVC power bits", 0x0000_0004),
                stored(0x74, "the Memory Stick connection bits", 0x0000_0003),
                stored(0x78, "the I/O enable bits", 0x3F3F_7FFE),
                stored(0x7C, "the GPIO enable bits", u32::MAX),
            ],
            memory_stick: MemoryStickConnection::default(),
            warnings: Warnings::new(DEVICE),
        }
    }

    pub fn insert_memory_stick(&mut self) {
        self.memory_stick.insert();
    }

    pub fn remove_memory_stick(&mut self) {
        self.memory_stick.remove();
    }

    /// Tells if a program asked for a CPU reset, and removes the request.
    pub fn take_cpu_reset(&mut self) -> bool {
        std::mem::take(&mut self.cpu_reset)
    }

    /// Tells if the next step changes the main CPU or its interrupt lines.
    pub(crate) fn has_request(&self) -> bool {
        self.cpu_reset || self.link.calls(Processor::Main)
    }

    /// The bus uses this for the main CPU.
    pub fn write_from(&mut self, from: Processor, offset: u32, value: u32) -> Result<(), Fault> {
        match offset {
            NMI_FLAGS => Ok(()),
            CPU_INTERRUPT => self.link.send_interrupt(from, value),
            CPU_SEMAPHORE => self.link.write_semaphore(from, value),
            RESET => {
                self.store(offset, value & !RESET_CPU)?;
                self.cpu_reset |= value & RESET_CPU != 0;
                Ok(())
            }
            PLL_FREQUENCY => self.change_pll(value & !PLL_CHANGE),
            MEMORY_SIZE_AND_VERSION => self.write_memory_size(value),
            MEMORY_STICK_STATE => self.clear_memory_stick_changes(value),
            _ => self.store(offset, value),
        }
    }

    fn clear_memory_stick_changes(&mut self, value: u32) -> Result<(), Fault> {
        let unknown = value & !CHANGES;
        if unknown != 0 {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "the Memory Stick state bits",
                value: unknown,
            });
        }
        self.memory_stick.clear(value);
        Ok(())
    }

    fn read_fuse_id(&mut self, offset: u32) -> u32 {
        self.warnings
            .add("gave an artificial fuse ID for the register", offset);
        if offset == FUSE_ID_LOW {
            ARTIFICIAL_FUSE_ID as u32
        } else {
            (ARTIFICIAL_FUSE_ID >> 32) as u32
        }
    }

    fn memory_size_and_version(&self) -> u32 {
        u32::from(self.chip_version) << 24 | self.unknown_field | MEMORY_32_MIB
    }

    fn write_memory_size(&mut self, value: u32) -> Result<(), Fault> {
        let field = value & UNKNOWN_FIELD;
        let size = value & !(VERSION_BITS | UNKNOWN_FIELD);
        if size != MEMORY_32_MIB || !matches!(field, 0 | UNKNOWN_FIELD_2) {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "the memory size",
                value,
            });
        }
        if field != 0 {
            self.warnings.add(
                "does not know the field beside the memory size, with the value",
                field >> 2,
            );
        }
        self.unknown_field = field;
        Ok(())
    }

    fn change_pll(&mut self, index: u32) -> Result<(), Fault> {
        self.store(PLL_FREQUENCY, index)?;
        if index != PLL_222_MHZ {
            self.warnings
                .add("the emulator keeps 222 MHz for the PLL index", index);
        }
        Ok(())
    }

    /// The machine needs it for each step, so a write calculates it.
    pub(crate) fn media_engine_state(&self) -> MediaEngineState {
        self.media_engine_state
    }

    /// See docs/hardware/media-engine.md#reset-and-clock
    fn find_media_engine_state(&self) -> MediaEngineState {
        if self.has_bit(RESET, RESET_MEDIA_ENGINE) {
            MediaEngineState::Reset
        } else if self.has_bit(BUS_CLOCK, MEDIA_ENGINE_CLOCK) {
            MediaEngineState::Running
        } else {
            MediaEngineState::NoClock
        }
    }

    fn has_bit(&self, offset: u32, bit: u32) -> bool {
        self.stored
            .iter()
            .any(|register| register.offset == offset && register.value & bit != 0)
    }

    fn store(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        let register = self
            .stored
            .iter_mut()
            .find(|register| register.offset == offset)
            .ok_or(unknown_register(offset))?;
        let unknown = value & !register.bits;
        if unknown != 0 {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: register.name,
                value: unknown,
            });
        }
        register.value = value;
        self.media_engine_state = self.find_media_engine_state();
        Ok(())
    }
}

impl Device for SystemRegisters {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            NMI_STATE => Ok(0),
            CPU_SEMAPHORE => Ok(self.link.semaphore()),
            FUSE_ID_LOW | FUSE_ID_HIGH => Ok(self.read_fuse_id(offset)),
            // A guess. See docs/hardware/sysreg.md#fuse-configuration
            FUSE_CONFIGURATION => Ok(0),
            MEMORY_STICK_STATE => Ok(self.memory_stick.register()),
            PLL_MULTIPLIER => Ok(MULTIPLIER_9),
            MEMORY_SIZE_AND_VERSION => Ok(self.memory_size_and_version()),
            _ => self
                .stored
                .iter()
                .find(|register| register.offset == offset)
                .map(|register| register.value)
                .ok_or(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        self.write_from(Processor::Main, offset, value)
    }

    fn interrupts(&self) -> u64 {
        self.memory_stick.interrupts()
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 3,
        };
        let Self {
            // The construction of the machine gives it.
            chip_version: _,
            cpu_reset,
            link,
            // It follows from the registers.
            media_engine_state: _,
            unknown_field,
            stored,
            memory_stick,
            warnings,
        } = self;
        file.section(id, |section| {
            section.value(cpu_reset)?;
            section.value(link)?;
            section.value(unknown_field)?;
            section.value(stored)?;
            section.value(memory_stick)?;
            section.value(warnings)
        })?;
        self.media_engine_state = self.find_media_engine_state();
        Ok(())
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

impl Value for Stored {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            // The construction gives them.
            offset: _,
            name: _,
            bits: _,
            value,
        } = self;
        section.value(value)?;
        section.check(*value & !self.bits == 0, self.name)
    }
}
