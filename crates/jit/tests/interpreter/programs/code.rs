//! Makes random instructions of all units. A program can have an exception, but no instruction that
//! the emulator does not know, with the usual contents of the registers.

use super::{ODD, PLACE, TAIL, TAIL_WORDS, WORD};
use crate::{
    coprocessors::{
        LV_Q, LV_S, LWC1, SV_Q, SV_S, SWC1,
        vfpu_program::{mfv, mfvc, mtv, mtvc, vpfxd, vpfxs, vpfxt},
    },
    encode::immediate,
    random::Random,
};
use psp_core::vfpu::Vfpu;

const FPU: u32 = 0x11 << 26;
const LOAD_WORD: u32 = 0x23;
const STORE_WORD: u32 = 0x2B;
/// `lw`, `sw`, `lwl`, `lwr`, `swl` and `swr`, and those of the FPU and the VFPU.
const ACCESSES: [u32; 12] = [
    LOAD_WORD, STORE_WORD, 0x22, 0x26, 0x2A, 0x2E, LWC1, SWC1, LV_S, SV_S, LV_Q, SV_Q,
];
/// `vadd`, `vsub`, `vmul`, `vscl`, `vcrs`, `vmin` and `vmax`, which have machine code.
const FREQUENT: [u32; 7] = [0x0C0, 0x0C1, 0x0C8, 0x0CA, 0x0CD, 0x0DA, 0x0DB];
const SPECIAL: [u32; 20] = [
    0x0000_0000,
    0x0000_0001,
    0x007F_FFFF,
    0x0080_0000,
    0x0080_0001,
    0x00FF_FFFF,
    0x0100_0000,
    0x1F80_0000,
    0x2000_0000,
    0x3F00_0000,
    0x3F7F_FFFF,
    0x3F80_0000,
    0x3F80_0001,
    0x4B00_0001,
    0x4EFF_FFFF,
    0x4F00_0000,
    0x5F80_0000,
    0x7F7F_FFFF,
    0x7F80_0000,
    0x7F80_0001,
];

pub fn pick<T: Copy>(random: &mut Random, values: &[T]) -> T {
    values[random.below(values.len() as u32) as usize]
}

/// The bits of a number for the FPU and the VFPU. Most of them have a usual size.
pub fn number(random: &mut Random) -> u32 {
    match random.below(5) {
        0 => pick(random, &SPECIAL) | random.next() & 1 << 31,
        1 => random.next(),
        2 => 0x7FC0_0000 | random.next() & 0x803F_FFFF,
        _ => 0x3E00_0000 + (random.next() & 0x81FF_FFFF),
    }
}

/// One instruction, or some that belong together.
pub fn part(random: &mut Random) -> Vec<u32> {
    match random.below(20) {
        0..=5 => vec![random.usual()],
        6..=9 => vec![fpu(random)],
        10..=13 => vfpu(random),
        14 | 15 => vec![access(random)],
        16 => vec![change_code(random)],
        _ => vec![branch(random), slot(random)],
    }
}

fn fpu(random: &mut Random) -> u32 {
    let [t, s, d] = [(); 3].map(|()| random.below(8));
    let single = |function: u32| FPU | 0x10 << 21 | t << 16 | s << 11 | d << 6 | function;
    match random.below(10) {
        // `cvt.s`
        0 => FPU | 0x14 << 21 | s << 11 | d << 6 | 0x20,
        1 => single(0x30 + random.below(16)),
        // `mfc1` and `mtc1`
        2 => FPU | pick(random, &[0, 4]) << 21 | random.register() << 16 | s << 11,
        // `cfc1`
        3 => FPU | 2 << 21 | random.register() << 16 | 31 << 11,
        4 => single(pick(random, &[0x0C, 0x0D, 0x0E, 0x0F, 0x24])),
        _ => single(random.below(8)),
    }
}

/// The prefixes and their instruction. A new VFPU must know them.
fn vfpu(random: &mut Random) -> Vec<u32> {
    loop {
        let mut words = Vec::new();
        if random.below(3) == 0 {
            words.push(vpfxs(source(random)));
        }
        if random.below(3) == 0 {
            words.push(vpfxt(source(random)));
        }
        if random.below(3) == 0 {
            words.push(vpfxd(random.next() & 0xFFF));
        }
        words.push(vector(random));
        let mut unit = Vfpu::new();
        if words
            .iter()
            .all(|word| unit.try_execute(*word, 0).is_some())
        {
            return words;
        }
    }
}

/// The usual lanes with some changes, or any prefix.
fn source(random: &mut Random) -> u32 {
    if random.below(2) == 0 {
        0xE4 | random.next() & random.next() & 0xF_FF00
    } else {
        random.next() & 0xF_FFFF
    }
}

fn vector(random: &mut Random) -> u32 {
    let registers = random.next() & 0x7F_FFFF;
    match random.below(12) {
        0 | 1 => 0x34 << 26 | random.below(8) << 16 | registers & 0xFFFF,
        2 => 0x34 << 26 | random.below(0x400) << 16 | registers & 0xFFFF,
        // `viim` and `vfim`
        3 => 0x37 << 26 | 3 << 24 | random.below(2) << 23 | registers,
        4 => 0x3C << 26 | random.below(8) << 23 | registers,
        5 => {
            let moves = [mfv, mfvc, mtv, mtvc];
            let kind = random.below(4) as usize;
            let register = [registers & 0x7F, 128 + (registers & 0xF)][kind % 2];
            moves[kind](register) & !(0x1F << 16) | random.register() << 16
        }
        6 => pick(random, &[0x18, 0x19, 0x1B]) << 26 | random.below(8) << 23 | registers,
        _ => pick(random, &FREQUENT) << 23 | registers,
    }
}

/// Some addresses are unusual, so that an exception or an access to a device occurs.
fn access(random: &mut Random) -> u32 {
    let base = if random.below(12) == 0 { ODD } else { PLACE };
    let opcode = pick(random, &ACCESSES);
    let (offset, low) = (random.below(0x40) * 4, random.below(4));
    let (register, offset) = match opcode {
        LV_S | SV_S => (random.below(32), offset | low),
        LV_Q | SV_Q => (random.below(32), offset & !15 | low & 1),
        LWC1 | SWC1 => (random.below(8), offset),
        LOAD_WORD | STORE_WORD => (random.register(), offset),
        _ => (random.register(), offset + low),
    };
    immediate(opcode, register, base as u32, offset as u16)
}

/// Writes an instruction into the end of the program.
fn change_code(random: &mut Random) -> u32 {
    let offset = random.below(TAIL_WORDS) * 4;
    immediate(STORE_WORD, WORD as u32, TAIL as u32, offset as u16)
}

/// A branch over some instructions, also a likely one.
fn branch(random: &mut Random) -> u32 {
    let distance = 1 + random.below(5) as u16;
    let [s, t] = [(); 2].map(|()| random.register());
    match random.below(6) {
        0 => FPU | 8 << 21 | random.below(4) << 16 | u32::from(distance),
        1 => immediate(0x01, random.below(4), s, distance),
        2 => immediate(0x14 + random.below(2), t, s, distance),
        3 => immediate(0x16 + random.below(2), 0, s, distance),
        _ => immediate(0x04 + random.below(2), t, s, distance),
    }
}

fn slot(random: &mut Random) -> u32 {
    match random.below(6) {
        0 => fpu(random),
        1 => vfpu(random).pop().unwrap_or_default(),
        2 => access(random),
        3 => change_code(random),
        _ => random.usual(),
    }
}
