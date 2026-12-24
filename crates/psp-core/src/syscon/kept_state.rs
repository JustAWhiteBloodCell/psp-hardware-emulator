//! The data that syscon keeps while the console is off. See docs/formats/syscon-state.md

use super::clock::CYCLES_PER_HALF_SECOND;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptState {
    pub(super) half_seconds: u32,
    /// The part of the present half second.
    pub(super) cycles: u32,
    pub(super) alarm: u32,
    pub(super) scratchpad: [u8; 32],
}

impl KeptState {
    pub const SIZE: usize = 44;

    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut bytes = [0; Self::SIZE];
        let (numbers, scratchpad) = bytes.split_at_mut(12);
        let values = [self.half_seconds, self.cycles, self.alarm];
        for (number, value) in numbers.as_chunks_mut().0.iter_mut().zip(values) {
            *number = value.to_le_bytes();
        }
        scratchpad.copy_from_slice(&self.scratchpad);
        bytes
    }

    /// Returns `None` if the part of the half second is too large.
    #[must_use]
    pub fn from_bytes(bytes: &[u8; Self::SIZE]) -> Option<Self> {
        let (numbers, scratchpad) = bytes.split_first_chunk::<12>()?;
        let &[half_seconds, cycles, alarm] = numbers.as_chunks().0 else {
            return None;
        };
        let state = Self {
            half_seconds: u32::from_le_bytes(half_seconds),
            cycles: u32::from_le_bytes(cycles),
            alarm: u32::from_le_bytes(alarm),
            scratchpad: scratchpad.try_into().ok()?,
        };
        (state.cycles < CYCLES_PER_HALF_SECOND).then_some(state)
    }
}
