//! See docs/design.md#saved-states

use super::MediaEngine;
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
    version: 1,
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
            is_in_reset,
            // They are 0 and false in a new machine, so the next step examines all parts again.
            quiet_steps: _,
            is_running: _,
        } = self;
        file.section(RESET, |section| section.value(is_in_reset))?;
        file.section(CPU, |section| cpu.state(section))?;
        file.section(VIDEO_UNIT, |section| cpu.video_unit.state(section))?;
        private.state(file)
    }
}
