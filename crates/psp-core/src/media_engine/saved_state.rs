//! See docs/design.md#saved-states

use super::MediaEngine;
use crate::cpu_clock;
use crate::saved_state::{SectionId, StateError, StateFile};

const CPU: SectionId = SectionId {
    name: "CPU",
    version: 1,
};
const RESET: SectionId = SectionId {
    name: "reset",
    version: 1,
};
const VIDEO_UNIT: SectionId = SectionId {
    name: "video unit",
    version: 2,
};

/// The unit did no work then.
const IDLE_VIDEO_UNIT: SectionId = SectionId {
    version: 1,
    ..VIDEO_UNIT
};

impl MediaEngine {
    /// The machine gives a scope to the file, because the names are the same as for the main CPU.
    pub fn saved_state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let Self {
            cpu,
            private,
            // A slot of each bus saves these parts.
            interrupt_controller: _,
            system_registers: _,
            vme: _,
            clock_ratio,
            speed,
            is_in_reset,
            // They are 0 and false in a new machine, so the next step examines all parts again.
            quiet_ticks: _,
            is_running: _,
        } = self;
        file.section(RESET, |section| section.value(is_in_reset))?;
        file.section(CPU, |section| cpu.state(section))?;
        if file.has_version(IDLE_VIDEO_UNIT) {
            file.section(IDLE_VIDEO_UNIT, |section| {
                cpu.video_unit.idle_state(section)
            })?;
        } else {
            file.section(VIDEO_UNIT, |section| cpu.video_unit.state(section))?;
        }
        private.state(file)?;
        // An old state does not have it. The register of that state gives the ratio.
        if file.is_without(cpu_clock::STATE) {
            speed.set_register(clock_ratio.borrow().value);
            return Ok(());
        }
        speed.state(file)
    }
}
