//! The ratios of the CPU clock and the bus clock. See docs/hardware/clock-ratio.md.

use crate::{
    cpu_clock::Ratio,
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    warning::{Warning, Warnings},
};

const DEVICE: &str = "clock ratio";
/// The numerator is in the upper half, and the denominator is in the lower half.
const RATIO_BITS: u32 = 0x01FF_01FF;

/// The CPU ratio changes the speed of the CPU. The bus ratio only keeps its value.
pub struct ClockRatio {
    cpu: u32,
    bus: u32,
    warnings: Warnings,
}

impl Default for ClockRatio {
    fn default() -> Self {
        Self {
            cpu: RATIO_BITS,
            bus: RATIO_BITS,
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl ClockRatio {
    /// Nothing for a ratio without a known speed. See docs/hardware/clock-ratio.md#emulation
    pub fn cpu(&self) -> Option<Ratio> {
        Ratio::of_register(self.cpu)
    }

    /// The register, and the warning for a frequency that the emulator does not have.
    fn register(&mut self, offset: u32) -> Result<(&mut u32, &'static str), Fault> {
        match offset {
            0 => Ok((
                &mut self.cpu,
                "the emulator keeps the old speed for the CPU ratio",
            )),
            4 => Ok((
                &mut self.bus,
                "the emulator keeps 111 MHz for the bus ratio",
            )),
            _ => Err(Fault::Register {
                device: DEVICE,
                offset,
            }),
        }
    }
}

impl Device for ClockRatio {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.register(offset).map(|(register, _)| *register)
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let (register, warning) = self.register(offset)?;
        if value & !RATIO_BITS != 0 {
            return Err(unsupported("the ratio bits", value & !RATIO_BITS));
        }
        if value & 0xFFFF == 0 {
            return Err(unsupported("the denominator", 0));
        }
        *register = value;
        let has_effect = offset == 0 && Ratio::of_register(value).is_some();
        if !has_effect && value >> 16 != value & 0xFFFF {
            self.warnings.add(warning, value);
        }
        Ok(())
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self { cpu, bus, warnings } = self;
        file.section(id, |section| {
            section.value(cpu)?;
            section.value(bus)?;
            section.value(warnings)
        })
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
