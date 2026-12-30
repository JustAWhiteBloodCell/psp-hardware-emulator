//! Each calculation of the FPU with usual, special and random numbers. The interpreter calculates
//! with integers only, so it does not depend on the host.

use crate::{
    coprocessors::{BOTH_ON, LWC1, SWC1},
    encode::{NOP, immediate, mtc0},
    pair::{DATA, Pair},
};

const STATUS: u32 = 12;
/// One case: the two operands, the result and the status.
const CASE: u16 = 16;
const SPECIAL: [u32; 24] = [
    0x0000_0000,
    0x0000_0001,
    0x007F_FFFF,
    0x0080_0000,
    0x0080_0001,
    0x00FF_FFFF,
    0x0100_0000,
    0x3EFF_FFFF,
    0x3F00_0000,
    0x3F7F_FFFF,
    0x3F80_0000,
    0x3F80_0001,
    0x3FC0_0000,
    0x4049_0FDB,
    0x4B00_0000,
    0x4B00_0001,
    0x4EFF_FFFF,
    0x4F00_0000,
    0x7E80_0000,
    0x7F7F_FFFF,
    0x7F80_0000,
    0x7F80_0001,
    0x7FC0_0000,
    0x7FFF_FFFF,
];

/// The status that the kernel gives to a thread, and one that traps nothing.
const USUAL: [u32; 2] = [0x0100_0E00, 0];

fn random(state: &mut u64) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 16) as u32
}

/// Special pairs, random bits, and numbers of almost the same size.
fn operands() -> Vec<[u32; 2]> {
    let signs = [0, 1 << 31];
    let mut pairs = Vec::new();
    for (a, b) in SPECIAL.iter().flat_map(|a| SPECIAL.map(|b| (*a, b))) {
        pairs.extend([[a | signs[0], b | signs[1]], [a | signs[1], b | signs[1]]]);
        pairs.push([a, b]);
    }
    let mut state = 0x1234_5678_9ABC_DEF1;
    for _ in 0..3000 {
        let [a, b] = [(); 2].map(|()| random(&mut state));
        pairs.push([a, b]);
        let near = 0x3F00_0000 + (a & 0x01FF_FFFF);
        pairs.push([near, 0x3F00_0000 + (b & 0x81FF_FFFF)]);
        pairs.push([near, (b & 0x8000_0000) | (near + (b & 0xFF))]);
        // Few bits, so many results are exact.
        pairs.push([a & 0xC7F0_0000, b & 0xC7F0_0000]);
    }
    pairs
}

fn single(function: u32) -> u32 {
    0x11 << 26 | 0x10 << 21 | 2 << 16 | 1 << 11 | 3 << 6 | function
}

/// Runs one instruction for all pairs, one block for each, and compares all results.
fn compare(instruction: u32, status: u32) {
    const FIRST: u32 = DATA + 0x10_0000;
    let store_status = [
        0x11 << 26 | 2 << 21 | 8 << 16 | 31 << 11,
        immediate(0x2B, 8, 4, 12),
    ];
    let code = [
        immediate(LWC1, 1, 4, 0),
        immediate(LWC1, 2, 4, 4),
        immediate(LWC1, 3, 4, 0),
        instruction,
        immediate(SWC1, 3, 4, 8),
        store_status[0],
        store_status[1],
        immediate(0x09, 4, 4, CASE),
        // `bne`, back to the first instruction.
        immediate(0x05, 5, 4, (-9_i16) as u16),
        NOP,
    ];
    let start = [mtc0(9, STATUS), 0x11 << 26 | 6 << 21 | 10 << 16 | 31 << 11];
    let operands = operands();
    let mut pair = Pair::new(&[start.as_slice(), &code].concat());
    let data: Vec<u32> = operands.iter().flat_map(|[a, b]| [*a, *b, 0, 0]).collect();
    pair.put(FIRST, &data);
    let end = FIRST + 4 * data.len() as u32;
    pair.set(&[(4, FIRST), (5, end), (9, BOTH_ON), (10, status)]);
    pair.run(2 + (code.len() * operands.len()) as u64);
    let results = pair.machines.each_ref().map(|machine| {
        let at = psp_core::address::PhysAddr(FIRST & 0x1FFF_FFFF);
        let bytes = machine.bus.memory.slice(at, 4 * data.len()).unwrap();
        bytes.to_vec()
    });
    for (number, (fast, slow)) in results[0].chunks(16).zip(results[1].chunks(16)).enumerate() {
        let [a, b] = operands[number];
        assert_eq!(fast, slow, "{instruction:#x} with {a:#010x} {b:#010x}");
    }
}

#[test]
fn each_calculation_is_exact_for_all_numbers() {
    for function in [
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x0C, 0x0D, 0x0E, 0x0F, 0x24,
    ] {
        // No exception is on, so each result is visible.
        compare(single(function), 0);
        compare(single(function), 1 << 24);
    }
}

#[test]
fn each_comparison_is_exact_for_all_numbers() {
    for function in 0x30..=0x3F {
        compare(single(function), 0);
    }
}

#[test]
fn an_integer_becomes_the_same_number() {
    compare(0x11 << 26 | 0x14 << 21 | 1 << 11 | 3 << 6 | 0x20, 0);
}

/// The machine code does not have these modes, so the interpreter must do the blocks.
#[test]
fn each_rounding_mode_gives_its_own_result() {
    for mode in 1..=3 {
        for function in [0x00, 0x02, 0x03, 0x04, 0x24] {
            compare(single(function), mode);
        }
    }
}

/// An enabled exception stops the instruction. The two machines must do this at the same number.
#[test]
fn an_enabled_exception_occurs_at_the_same_instruction() {
    for status in [USUAL[0], 1 << 7, 1 << 8] {
        for function in [0x00, 0x02, 0x03, 0x04, 0x07, 0x0D, 0x3C] {
            for [a, b] in SPECIAL.iter().flat_map(|a| SPECIAL.map(|b| [*a, b])) {
                exception(single(function), status, [a, b]);
            }
        }
    }
}

fn exception(instruction: u32, status: u32, [a, b]: [u32; 2]) {
    // The instruction is one time in a line, and one time in a delay slot.
    thread_local! {
        static PAIR: std::cell::RefCell<Option<Pair>> = const { std::cell::RefCell::new(None) };
    }
    PAIR.with_borrow_mut(|kept| {
        let pair = kept.get_or_insert_with(|| Pair::new(&[]));
        run_exception(pair, instruction, status, [a, b]);
    });
}

fn run_exception(pair: &mut Pair, instruction: u32, status: u32, [a, b]: [u32; 2]) {
    const EBASE: u32 = 25;
    const PROGRAM: u32 = DATA + 0x2000;
    let handler = DATA + 0x1000;
    let to_fpu = |cpu: u32, fpu: u32| 0x11 << 26 | 4 << 21 | cpu << 16 | fpu << 11;
    pair.put(handler, &[immediate(0x09, 20, 20, 1), 0x0000_000F]);
    pair.put(
        PROGRAM,
        &[
            mtc0(9, STATUS),
            mtc0(12, EBASE),
            0x11 << 26 | 6 << 21 | 10 << 16 | 31 << 11,
            to_fpu(6, 1),
            to_fpu(7, 2),
            immediate(0x09, 11, 11, 1),
            instruction,
            immediate(0x09, 11, 11, 2),
            // `beq` that jumps over one instruction.
            immediate(0x04, 0, 0, 2),
            instruction,
            immediate(0x09, 11, 11, 4),
            immediate(0x09, 11, 11, 8),
        ],
    );
    pair.set(&[
        (6, a),
        (7, b),
        (9, BOTH_ON),
        (10, status),
        (11, 0),
        (12, handler),
        (20, 0),
    ]);
    pair.each(|machine| machine.cpu.set_pc(psp_core::address::VirtAddr(PROGRAM)));
    // After an exception, the handler and `sync` follow, and then empty memory.
    pair.run(8);
    pair.run(3);
}
