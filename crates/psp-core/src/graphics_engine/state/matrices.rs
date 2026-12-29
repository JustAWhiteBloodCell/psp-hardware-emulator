//! The matrices, as a draw uses them and as the registers show them.
//! See docs/hardware/graphics-engine.md#values-after-the-end-of-a-matrix

use super::{
    super::command::{self, Command},
    float,
};
use crate::saved_state::{Section, StateError};

const VALUES: usize = 148;

/// The location of a matrix in the registers.
pub(super) struct Matrix {
    select: u8,
    pub(super) first: usize,
    count: u32,
    /// The bits of the index that the register keeps.
    index_mask: u32,
}

pub(super) const BONE: Matrix = matrix(command::BONE_MATRIX, 0, 96, 0x7F);
pub(super) const WORLD: Matrix = matrix(command::WORLD_MATRIX, 96, 12, 0xF);
pub(super) const VIEW: Matrix = matrix(command::VIEW_MATRIX, 108, 12, 0xF);
pub(super) const PROJECTION: Matrix = matrix(command::PROJECTION_MATRIX, 120, 16, 0xF);
pub(super) const TEXTURE: Matrix = matrix(command::TEXTURE_MATRIX, 136, 12, 0xF);
const ALL: [Matrix; 5] = [BONE, WORLD, VIEW, PROJECTION, TEXTURE];

const fn matrix(select: u8, first: usize, count: u32, index_mask: u32) -> Matrix {
    Matrix {
        select,
        first,
        count,
        index_mask,
    }
}

impl Matrix {
    fn show_index(&self, index: u32, commands: &mut [u32; 256]) {
        commands[usize::from(self.select)] = u32::from(self.select) << 24 | index & self.index_mask;
    }
}

#[derive(Clone)]
pub(super) struct Matrices {
    /// The values that a draw uses.
    values: [u32; VALUES],
    /// The values that the registers show.
    shown: [u32; VALUES],
    /// The next index in `values` for each matrix. After the last value, it does not change.
    next: [u32; ALL.len()],
}

impl Default for Matrices {
    fn default() -> Self {
        Self {
            values: [0; VALUES],
            shown: [0; VALUES],
            next: [0; ALL.len()],
        }
    }
}

impl Matrices {
    /// Returns false if this is not a command for a matrix.
    pub(super) fn set(&mut self, command: Command, commands: &mut [u32; 256]) -> bool {
        for (number, matrix) in ALL.iter().enumerate() {
            if command.number() == matrix.select {
                self.next[number] = command.argument() & matrix.index_mask;
                matrix.show_index(command.argument(), commands);
                return true;
            }
            if command.number() == matrix.select + 1 {
                self.set_value(number, command.argument(), commands);
                return true;
            }
        }
        false
    }

    fn set_value(&mut self, number: usize, value: u32, commands: &mut [u32; 256]) {
        let (matrix, next) = (&ALL[number], &mut self.next[number]);
        if *next < matrix.count {
            self.values[matrix.first + *next as usize] = value;
            *next += 1;
        }
        let index = Command(commands[usize::from(matrix.select)]).argument();
        if let Some(shown) = self.shown.get_mut(matrix.first + index as usize) {
            *shown = value;
        }
        matrix.show_index(index + 1, commands);
        commands[usize::from(matrix.select) + 1] = u32::from(matrix.select + 1) << 24;
    }

    /// The register of a value. The first one is 0.
    pub(super) fn register(&self, number: usize) -> Option<u32> {
        self.shown.get(number).copied()
    }

    pub(super) fn floats<const N: usize>(&self, first: usize) -> [f32; N] {
        std::array::from_fn(|index| float(self.values[first + index]))
    }

    pub(super) fn state_of_values(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        section.value(&mut self.values)
    }

    pub(super) fn state_of_registers(
        &mut self,
        section: &mut Section<'_>,
    ) -> Result<(), StateError> {
        section.value(&mut self.shown)?;
        section.value(&mut self.next)
    }

    /// An old state has only the values of a draw. There, an index after the last value was a fault.
    pub(super) fn show_values(&mut self, commands: &mut [u32; 256]) {
        self.shown = self.values;
        for (matrix, next) in ALL.iter().zip(&mut self.next) {
            *next = Command(commands[usize::from(matrix.select)]).argument();
            matrix.show_index(*next, commands);
        }
    }
}
