//! Runs a case on our CPU, with the same steps as the recorder.

use crate::{
    encode::{immediate, special},
    machine::{CODE, DATA, Machine},
    reader::{CODE_WORDS, Case},
    state::*,
};
use psp_core::address::VirtAddr;

const FPU_AND_VFPU_ON: u32 = 3 << 29;
const END: u32 = CODE + CODE_WORDS as u32 * 4;
/// The moves have their place after the case, and use this register.
const MOVE: u32 = END + 0x20;
const HELPER: usize = 9;
/// This register has the address of the memory of the case.
const MEMORY_REGISTER: usize = 6;
const LINK_REGISTER: usize = 31;
/// A case with a branch can also run some words twice.
const MOST_STEPS: usize = 4 * CODE_WORDS;

const COP1: u32 = 0x11;
const COP2: u32 = 0x12;

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Complete(Vec<u32>),
    /// Our machine does not emulate an instruction of the case.
    Stopped,
    /// The program did not get to its end, for example because of an exception.
    Lost,
}

pub fn run(case: &Case) -> Outcome {
    let mut console = Console(Machine::new(&case.code).with_status(FPU_AND_VFPU_ON));
    console.load(&case.before);
    for _ in 0..MOST_STEPS {
        let Console(machine) = &mut console;
        if machine.cpu.pc() == VirtAddr(END) {
            return Outcome::Complete(console.state(case.before.len()));
        }
        if machine.cpu.step(&mut machine.bus).is_err() {
            return Outcome::Stopped;
        }
    }
    Outcome::Lost
}

struct Console(Machine);

impl Console {
    fn load(&mut self, state: &[u32]) {
        if let Some(vectors) = state.get(VECTORS) {
            for (index, &value) in vectors.iter().enumerate() {
                self.give(vector_move(7, vector_number(index)), value);
            }
            for (number, &value) in CONTROL_NUMBERS.into_iter().zip(&state[CONTROLS]) {
                self.give(vector_move(7, 128 + number), value);
            }
        }
        for (number, &value) in (0..).zip(&state[FLOATS]) {
            self.give(float_move(4, number), value);
        }
        self.give(float_move(6, 31), state[FPU_STATUS]);
        self.give(special(0x11, 0, HELPER as u32, 0, 0), state[HI]);
        self.give(special(0x13, 0, HELPER as u32, 0, 0), state[LO]);
        let Self(machine) = self;
        for (address, &value) in (DATA..).step_by(4).zip(&state[MEMORY]) {
            machine.store(address, value);
        }
        for (number, &value) in (FIRST_GENERAL..).zip(&state[GENERAL]) {
            machine.cpu.set_register(number, value);
        }
        machine.cpu.set_register(MEMORY_REGISTER, DATA);
        let link = CODE.wrapping_add(state[LINK]);
        machine.cpu.set_register(LINK_REGISTER, link);
        machine.cpu.set_pc(VirtAddr(CODE));
    }

    fn state(&mut self, size: usize) -> Vec<u32> {
        (0..size).map(|place| self.word(place)).collect()
    }

    fn word(&mut self, place: usize) -> u32 {
        let target = HELPER as u32;
        match place {
            HI => self.take(special(0x10, target, 0, 0, 0)),
            LO => self.take(special(0x12, target, 0, 0, 0)),
            LINK => self.0.cpu.register(LINK_REGISTER).wrapping_sub(CODE),
            FPU_STATUS => self.take(float_move(2, 31)),
            _ if GENERAL.contains(&place) => self.0.cpu.register(place + FIRST_GENERAL),
            _ if FLOATS.contains(&place) => self.take(float_move(0, (place - FLOATS.start) as u32)),
            _ if MEMORY.contains(&place) => self.0.load(DATA + (place - MEMORY.start) as u32 * 4),
            _ if VECTORS.contains(&place) => {
                self.take(vector_move(3, vector_number(place - VECTORS.start)))
            }
            _ => {
                let number = CONTROL_NUMBERS[place - CONTROLS.start];
                self.take(vector_move(3, 128 + number))
            }
        }
    }

    /// Runs a move from the helper register.
    fn give(&mut self, instruction: u32, value: u32) {
        let Self(machine) = self;
        machine.cpu.set_register(HELPER, value);
        machine.store(MOVE, instruction);
        machine.cpu.set_pc(VirtAddr(MOVE));
        machine.cpu.step(&mut machine.bus).unwrap();
    }

    /// Runs a move to the helper register.
    fn take(&mut self, instruction: u32) -> u32 {
        self.give(instruction, 0);
        self.0.cpu.register(HELPER)
    }
}

/// `mfc1`, `cfc1`, `mtc1` and `ctc1` are the types 0, 2, 4 and 6.
fn float_move(move_type: u32, register: u32) -> u32 {
    immediate(COP1, HELPER as u32, move_type, (register << 11) as u16)
}

/// `mfv` is the type 3 and `mtv` is the type 7. The control registers start at 128.
fn vector_move(move_type: u32, register: u32) -> u32 {
    immediate(COP2, HELPER as u32, move_type, register as u16)
}

fn vector_number(index: usize) -> u32 {
    let [matrix, column, row] = vector_place(index);
    row << 5 | matrix << 2 | column
}

/// A state in which each word has its own value, and the prefixes have no effect.
#[cfg(test)]
pub fn numbered(kind: Kind) -> Vec<u32> {
    let mut state: Vec<u32> = (0x100..).take(kind.size()).collect();
    state[LINK] = 0;
    state[FPU_STATUS] = 1;
    if kind == Kind::Vector {
        state[CONTROLS].copy_from_slice(&[0xE4, 0xE4, 0, 5, 0, 1, 2, 3, 4, 5, 6, 7]);
        state[CONTROLS][4..]
            .iter_mut()
            .for_each(|word| *word |= 0x3F80_0000);
    }
    state
}

#[cfg(test)]
pub fn case(kind: Kind, code: &[u32], changes: &[(usize, u32)]) -> Case {
    let before = numbered(kind);
    let mut after = before.clone();
    for &(place, value) in changes {
        after[place] = value;
    }
    let mut words = [0; CODE_WORDS];
    words[..code.len()].copy_from_slice(code);
    let code = words;
    Case {
        code,
        before,
        after,
    }
}

#[cfg(test)]
fn assert_complete(case: &Case) {
    assert_eq!(run(case), Outcome::Complete(case.after.clone()));
}

#[test]
fn a_program_without_an_effect_keeps_each_word() {
    assert_complete(&case(Kind::Scalar, &[], &[]));
    assert_complete(&case(Kind::Vector, &[], &[]));
}

#[test]
fn a_case_changes_the_registers_and_the_memory() {
    // addu $2, $3, $4; sw $2, 4($6); mthi $5; mtc1 $3, $f2; bltzal $0, end; nop
    let code = [
        special(0x21, 2, 3, 4, 0),
        immediate(0x2B, 2, 6, 4),
        special(0x11, 0, 5, 0, 0),
        COP1 << 26 | 4 << 21 | 3 << 16 | 2 << 11,
        immediate(1, 0x10, 0, 1),
    ];
    let changes = [
        (GENERAL.start, 0x203),
        (MEMORY.start + 1, 0x203),
        (HI, 0x103),
        (FLOATS.start + 2, 0x101),
        (LINK, 24),
    ];
    assert_complete(&case(Kind::Scalar, &code, &changes));
}

#[test]
fn a_case_changes_the_vector_registers() {
    // vmov.p C000, C100 and vpfxs 0x1B
    let code = [0xD000_0480, 0xDC00_001B];
    let first = VECTORS.start;
    let changes = [
        (first, 0x100 + first as u32 + 16),
        (first + 1, 0x100 + first as u32 + 17),
        (CONTROLS.start, 0x1B),
    ];
    assert_complete(&case(Kind::Vector, &code, &changes));
}

#[test]
fn a_case_that_does_not_get_to_its_end_has_no_state() {
    let unknown = case(Kind::Scalar, &[0x7000_003F], &[]);
    assert_eq!(run(&unknown), Outcome::Stopped);
    // syscall
    let exception = case(Kind::Scalar, &[0x0000_000C], &[]);
    assert_eq!(run(&exception), Outcome::Lost);
}
