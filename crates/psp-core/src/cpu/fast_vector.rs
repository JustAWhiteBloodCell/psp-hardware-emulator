//! The registers of the VFPU as bytes, for the decoded code. See docs/design.md#decoded-code

use super::Cpu;
use crate::vfpu::{Size, Vector};

/// `number` is the number of the vector in the instruction.
impl Cpu {
    pub(super) fn single(&self, number: u8) -> [u8; 4] {
        self.vfpu.read(vector(number, Size::Single))[0].to_le_bytes()
    }

    pub(super) fn set_single(&mut self, number: u8, bytes: [u8; 4]) {
        let values = [Some(u32::from_le_bytes(bytes)), None, None, None];
        self.vfpu.write(vector(number, Size::Single), values);
    }

    pub(super) fn quad(&self, number: u8) -> [u8; 16] {
        let words = self.vfpu.read(vector(number, Size::Quad));
        let mut bytes = [0; 16];
        bytes.copy_from_slice(words.map(u32::to_le_bytes).as_flattened());
        bytes
    }

    pub(super) fn set_quad(&mut self, number: u8, bytes: [u8; 16]) {
        let words = bytes.as_chunks().0;
        let values = std::array::from_fn(|lane| Some(u32::from_le_bytes(words[lane])));
        self.vfpu.write(vector(number, Size::Quad), values);
    }
}

fn vector(number: u8, size: Size) -> Vector {
    Vector::new(number.into(), size)
}
