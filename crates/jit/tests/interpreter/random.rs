//! Random blocks with random registers. They have calculations, loads, stores and a branch.

use crate::{
    encode::immediate,
    pair::{DATA, Pair},
};

const PLACE: u32 = DATA + 0x8000;
const FUNCTIONS: [u32; 28] = [
    0x00, 0x02, 0x03, 0x04, 0x06, 0x07, 0x0A, 0x0B, 0x10, 0x11, 0x12, 0x13, 0x18, 0x19, 0x1A, 0x1B,
    0x1C, 0x1D, 0x21, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2A, 0x2B, 0x2C, 0x2D,
];
const IMMEDIATES: [u32; 7] = [0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F];
const ACCESSES: [u32; 12] = [
    0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x28, 0x29, 0x2A, 0x2B, 0x2E,
];

pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as u32
    }

    pub fn below(&mut self, end: u32) -> u32 {
        self.next() % end
    }

    /// Registers 2 to 9, and sometimes register 0. Register 16 has the address of the data.
    pub fn register(&mut self) -> u32 {
        if self.below(8) == 0 {
            0
        } else {
            2 + self.below(8)
        }
    }

    pub fn usual(&mut self) -> u32 {
        let [s, t, d] = [(); 3].map(|()| self.register());
        match self.below(5) {
            0 | 1 => {
                let function = FUNCTIONS[self.below(FUNCTIONS.len() as u32) as usize];
                let shift = if function < 4 { self.below(32) } else { 0 };
                // Bit 0 of `rs` selects a rotation.
                let s = if matches!(function, 0 | 3) { 0 } else { s };
                s << 21 | t << 16 | d << 11 | shift << 6 | function
            }
            2 => {
                let opcode = IMMEDIATES[self.below(7) as usize];
                let s = if opcode == 0x0F { 0 } else { s };
                immediate(opcode, t, s, self.next() as u16)
            }
            3 => self.bits(t, s, d),
            _ => {
                let opcode = ACCESSES[self.below(12) as usize];
                let size = match opcode {
                    0x23 | 0x2B => 4,
                    0x21 | 0x25 | 0x29 => 2,
                    _ => 1,
                };
                immediate(opcode, t, 16, (self.below(0x100 / size) * size) as u16)
            }
        }
    }

    fn bits(&mut self, t: u32, s: u32, d: u32) -> u32 {
        let (first, size) = (self.below(32), self.below(32));
        let (low, high) = (first.min(size), first.max(size));
        let word = 0x1F << 26 | s << 21 | t << 16;
        match self.below(4) {
            0 => word | (high - low) << 11 | low << 6,
            1 => word | high << 11 | low << 6 | 0x04,
            2 => 0x1F << 26 | t << 16 | d << 11 | 0x10 << 6 | 0x20,
            _ => 0x1F << 26 | t << 16 | d << 11 | 0x18 << 6 | 0x20,
        }
    }

    /// A branch to the word after the next one, or over it.
    fn branch(&mut self) -> u32 {
        let [s, t] = [(); 2].map(|()| self.register());
        match self.below(8) {
            0 => immediate(0x04, t, s, 2),
            1 => immediate(0x05, t, s, 2),
            2 => immediate(0x06, 0, s, 2),
            3 => immediate(0x07, 0, s, 2),
            4 => immediate(0x14, t, s, 2),
            5 => immediate(0x15, t, s, 2),
            6 => immediate(0x01, self.below(4), s, 2),
            _ => immediate(0x04, s, s, 2),
        }
    }

    pub fn value(&mut self) -> u32 {
        match self.below(4) {
            0 => self.below(4),
            1 => 0x8000_0000_u32.wrapping_sub(self.below(3)),
            2 => u32::MAX - self.below(3),
            _ => self.next(),
        }
    }
}

#[test]
fn random_blocks_give_the_same_result() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut pair = Pair::new(&[]);
    for round in 0..3000_u32 {
        let size = 1 + random.below(24);
        let mut code: Vec<u32> = (0..size).map(|_| random.usual()).collect();
        code.extend([random.branch(), random.usual(), random.usual()]);
        let at = PLACE + round % 200 * 0x100;
        pair.put(at, &code);
        for _ in 0..3 {
            for number in 2..10 {
                pair.set(&[(number, random.value())]);
            }
            pair.set(&[(16, DATA)]);
            pair.run_from(at, u64::from(size) + 2);
        }
    }
    pair.compare_saved_states();
}
