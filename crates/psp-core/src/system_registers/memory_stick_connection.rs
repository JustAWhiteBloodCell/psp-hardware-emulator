//! Tells the CPU if there is a stick. See docs/hardware/sysreg.md#memory-stick-connection.

use crate::saved_state::{Section, StateError, Value};

const PRESENT: u32 = 1 << 8;
/// The order of the two changes is a guess.
const INSERTED: u32 = 1 << 9;
const REMOVED: u32 = 1 << 10;
pub(super) const CHANGES: u32 = INSERTED | REMOVED;

const INSERTED_LINE: u64 = 1 << 60;
const REMOVED_LINE: u64 = 1 << 61;

#[derive(Default)]
pub(super) struct MemoryStickConnection {
    has_stick: bool,
    /// The bits of the register that no program cleared yet.
    changes: u32,
}

impl MemoryStickConnection {
    pub(super) fn insert(&mut self) {
        self.has_stick = true;
        self.changes |= INSERTED;
    }

    pub(super) fn remove(&mut self) {
        self.has_stick = false;
        self.changes |= REMOVED;
    }

    pub(super) fn register(&self) -> u32 {
        let state = if self.has_stick { PRESENT } else { 0 };
        state | self.changes
    }

    pub(super) fn clear(&mut self, changes: u32) {
        self.changes &= !changes;
    }

    pub(super) fn interrupts(&self) -> u64 {
        [(INSERTED, INSERTED_LINE), (REMOVED, REMOVED_LINE)]
            .into_iter()
            .filter(|(change, _)| self.changes & change != 0)
            .fold(0, |lines, (_, line)| lines | line)
    }
}

impl Value for MemoryStickConnection {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { has_stick, changes } = self;
        section.value(has_stick)?;
        section.value(changes)?;
        section.check(*changes & !CHANGES == 0, "the changes of the Memory Stick")
    }
}
