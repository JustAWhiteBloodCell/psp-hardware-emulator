//! The random numbers. See docs/hardware/vfpu.md#random-numbers.

use super::{
    Unknown, Vfpu,
    prefix::{Destination, Prefixes, Source},
    register::{Size, Vector},
};

/// The control registers of the state. Only the low 20 bits can change.
pub type Registers = [u32; 8];

const EXPONENT: u32 = 0x3F80_0000;
const FRACTION: u32 = 0x007F_FFFF;
/// Bits 16 and 17 of the instructions.
const VRNDS: u32 = 0;
const VRNDI: u32 = 1;
const VRNDF1: u32 = 2;

/// Three generators. The result is their sum.
struct State {
    linear: u32,
    shift: u32,
    /// The last two values of the generator with a carry, the older one first.
    last: [u32; 2],
    carry: u32,
}

impl State {
    fn from_seed(seed: u32) -> Self {
        Self {
            linear: seed,
            shift: seed,
            last: [seed; 2],
            carry: seed,
        }
    }

    fn unpack(registers: Registers) -> Self {
        let word = |index: usize| registers[index] & 0xFFFF | registers[index + 4] << 16;
        let carry = registers
            .into_iter()
            .rev()
            .fold(0, |carry, register| carry << 4 | register >> 16 & 0xF);
        Self {
            linear: word(0),
            shift: word(1),
            last: [word(2), word(3)],
            carry,
        }
    }

    fn pack(&self) -> Registers {
        let words = [self.linear, self.shift, self.last[0], self.last[1]];
        std::array::from_fn(|index| {
            let half = words[index % 4] >> (index / 4 * 16) & 0xFFFF;
            let carry = self.carry >> (index * 4) & 0xF;
            EXPONENT | carry << 16 | half
        })
    }

    fn next(&mut self) -> u32 {
        self.linear = self.linear.wrapping_mul(69069).wrapping_add(1);
        self.shift ^= self.shift << 13;
        self.shift ^= self.shift >> 17;
        self.shift ^= self.shift << 5;
        let [older, newer] = self.last;
        let sum = (newer << 1).wrapping_add(older).wrapping_add(self.carry);
        // This carry ignores the low bits, so it is not always the carry of the sum.
        self.carry = ((older >> 2) + (newer >> 3) + (self.carry >> 2)) >> 30;
        self.last = [newer, sum];
        self.linear
            .wrapping_add(self.shift)
            .wrapping_add(self.last[1])
    }
}

impl Vfpu {
    /// `vrnds`, `vrndi`, `vrndf1` and `vrndf2`.
    pub(super) fn random(&mut self, instruction: u32, prefixes: Prefixes) -> Result<(), Unknown> {
        let operation = instruction >> 16 & 3;
        if operation == VRNDS {
            return self.set_seed(instruction, prefixes);
        }
        if instruction & 0x7F00 != 0 {
            return Err(Unknown);
        }
        let size = Size::of(instruction);
        let mut state = State::unpack(self.control.random);
        let mut results = [None; 4];
        let mut d = prefixes.d;
        for lane in (0..size.lanes()).rev() {
            let bits = state.next();
            let value = match operation {
                VRNDI => bits,
                VRNDF1 => EXPONENT | bits & FRACTION,
                _ => 0x4000_0000 | bits & FRACTION,
            };
            results[lane] =
                std::mem::replace(&mut d, Destination::NO_EFFECT).apply_to_single(value);
        }
        self.control.random = state.pack();
        self.write(Vector::new(instruction, size), results);
        Ok(())
    }

    fn set_seed(&mut self, instruction: u32, prefixes: Prefixes) -> Result<(), Unknown> {
        if prefixes.s != Source::NO_EFFECT || Size::of(instruction) != Size::Single {
            return Err(Unknown);
        }
        let [seed, ..] = self.read(Vector::new(instruction >> 8, Size::Single));
        self.control.random = State::from_seed(seed).pack();
        Ok(())
    }
}
