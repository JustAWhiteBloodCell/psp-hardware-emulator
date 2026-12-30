//! Random calculations of the VFPU with special numbers and with prefixes. The interpreter
//! calculates with integers only.

use crate::{
    coprocessors::{
        BOTH_ON, LV_Q, SV_Q,
        vfpu_program::{mfv, mtv, vpfxd, vpfxs, vpfxt},
    },
    encode::{immediate, mtc0},
    pair::{DATA, Pair},
};

const STATUS: u32 = 12;
const CODE: u32 = DATA + 0x8000;
const VALUES: u32 = DATA + 0x100;
const SPECIAL: [u32; 16] = [
    0x0000_0000,
    0x0000_0001,
    0x007F_FFFF,
    0x0080_0000,
    0x0080_0001,
    0x0100_0000,
    0x1F80_0000,
    0x3F7F_FFFF,
    0x3F80_0000,
    0x3F80_0001,
    0x4B00_0001,
    0x5F80_0000,
    0x7F7F_FFFF,
    0x7F80_0000,
    0x7F80_0001,
    0x7FC0_0000,
];
/// `vadd`, `vsub`, `vmul`, `vscl`, `vmin` and `vmax`.
const TWO: [u32; 6] = [0x0C0, 0x0C1, 0x0C8, 0x0CA, 0x0DA, 0x0DB];
const VCRS: u32 = 0x0CD;
const VCRS_SIZE: u32 = 1 << 15;
/// `vmov`, `vabs`, `vneg`, `vsat0` and `vsat1`.
const ONE: [u32; 5] = [0, 1, 2, 4, 5];
/// `vzero` and `vone`.
const NONE: [u32; 2] = [6, 7];
/// The bits for one to four lanes.
const SIZES: [u32; 4] = [0, 1 << 7, 1 << 15, 1 << 15 | 1 << 7];

struct Random(u64);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as u32
    }

    fn below(&mut self, end: usize) -> usize {
        self.next() as usize % end
    }

    fn number(&mut self) -> u32 {
        match self.below(4) {
            0 => SPECIAL[self.below(SPECIAL.len())] | self.next() & 1 << 31,
            1 => self.next(),
            // Usual numbers, so that all lanes can use the fast part.
            _ => 0x3E00_0000 + (self.next() & 0x81FF_FFFF),
        }
    }

    /// Each lane selects a lane that the vector has.
    fn source(&mut self, lanes: usize) -> u32 {
        let selected = (0..4).fold(0, |all, lane| {
            all | (self.below(lanes) as u32) << (2 * lane)
        });
        let flags = self.next() & self.next() & 0xFFF << 8;
        selected | flags
    }

    fn prefixes(&mut self, lanes: usize) -> Vec<u32> {
        let mut words = Vec::new();
        if self.below(3) == 0 {
            words.push(vpfxs(self.source(lanes)));
        }
        if self.below(3) == 0 {
            words.push(vpfxt(self.source(lanes)));
        }
        if self.below(3) == 0 {
            let limits = [0, 0x55, 0xFF, self.next() & 0xFF][self.below(4)];
            words.push(vpfxd(limits | (self.next() & self.next() & 0xF) << 8));
        }
        words
    }

    fn calculation(&mut self) -> u32 {
        let lanes = self.below(4);
        let size = SIZES[lanes];
        let registers = self.next() & 0x007F_7F7F;
        match self.below(8) {
            0 => VCRS << 23 | VCRS_SIZE | registers,
            1..=4 => TWO[self.below(TWO.len())] << 23 | size | registers,
            5 | 6 => 0x34 << 26 | ONE[self.below(ONE.len())] << 16 | size | registers & 0x7F7F,
            _ => 0x34 << 26 | NONE[self.below(NONE.len())] << 16 | size | registers & 0x7F,
        }
    }
}

/// Loads or stores all 128 registers.
fn all_registers(opcode: u32) -> Vec<u32> {
    let one = |line: u32| immediate(opcode, line & 0x1F, 16, (0x100 + 16 * line) as u16);
    (0..32).map(one).collect()
}

fn size_of(calculation: u32) -> usize {
    SIZES
        .iter()
        .position(|size| *size == calculation & SIZES[3])
        .map_or(4, |lanes| lanes + 1)
}

#[test]
fn random_calculations_give_the_same_registers() {
    calculate(&mut Pair::new(&[]), 1500);
}

pub fn calculate(pair: &mut Pair, rounds: u32) {
    let mut random = Random(0x0123_4567_89AB_CDEF);
    pair.put(crate::pair::CODE, &[mtc0(9, STATUS)]);
    pair.set(&[(9, BOTH_ON), (16, DATA)]);
    pair.run(1);
    for round in 0..rounds {
        let values: Vec<u32> = (0..128).map(|_| random.number()).collect();
        pair.put(VALUES, &values);
        let mut code = all_registers(LV_Q);
        for _ in 0..4 {
            let calculation = random.calculation();
            code.extend(random.prefixes(size_of(calculation)));
            code.push(calculation);
        }
        code.push(mfv(random.next() & 0x7F) | 2 << 16);
        code.push(mtv(random.next() & 0x7F) | 2 << 16);
        let at = CODE + round % 64 * 0x200;
        pair.put(at, &code);
        pair.run_from(at, code.len() as u64);
        if round % 16 == 0 {
            pair.compare_saved_states();
        }
        compare_registers(pair, round);
    }
}

fn compare_registers(pair: &mut Pair, round: u32) {
    let store = all_registers(SV_Q);
    let at = CODE + 0x1_0000 + round % 8 * 0x200;
    pair.put(at, &store);
    pair.run_from(at, store.len() as u64);
    let words = pair.machines.each_ref().map(|machine| {
        let place = psp_core::address::PhysAddr(VALUES & 0x1FFF_FFFF);
        machine.bus.memory.slice(place, 512).unwrap().to_vec()
    });
    assert_eq!(words[0], words[1], "round {round}");
}
