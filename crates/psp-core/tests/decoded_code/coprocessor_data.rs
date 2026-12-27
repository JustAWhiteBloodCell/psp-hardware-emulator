//! Loads and stores of the FPU and the VFPU. The fast part does the usual cases, and `step` does
//! the others.

use crate::{
    coprocessors::{BOTH_ON, LWC1, SWC1, compare, data, pair},
    encode::{NOP, immediate, jump},
    pair::{CODE, DATA, Pair},
};
use psp_core::address::PhysAddr;

/// The number of instructions before the program.
const START: u64 = 4;
/// The handler of the exceptions has this number of instructions.
const HANDLER: u64 = 6;
const EXCEPTIONS: usize = 20;
const PROGRAM: u32 = CODE + 0x40;

struct Kind {
    load: u32,
    store: u32,
    size: u32,
}

const KINDS: [Kind; 1] = [Kind {
    load: LWC1,
    store: SWC1,
    size: 4,
}];

fn add(value: u16) -> u32 {
    immediate(0x09, 2, 2, value)
}

/// The program uses register 9 as its address, and this is its value.
fn at(address: u32, program: &[u32]) -> Pair {
    let mut pair = pair(BOTH_ON, program);
    pair.set(&[(9, address)]);
    pair
}

#[test]
fn each_register_of_the_fpu() {
    for register in 0..32 {
        let offset = (register % 8 * 4) as u16;
        let program = [data(LWC1, register, offset), data(SWC1, register, 0x40)];
        let pair = compare(BOTH_ON, &program);
        let memory = &pair.machines[0].bus.memory;
        let start = PhysAddr(DATA & 0x1FFF_FFFF);
        let bytes = memory.slice(start, 0x44).unwrap();
        assert_eq!(bytes[usize::from(offset)..][..4], bytes[0x40..]);
    }
}

#[test]
fn an_address_without_alignment_gives_an_exception() {
    for Kind { load, store, size } in KINDS {
        for opcode in [load, store] {
            let mut pair = at(DATA + size / 2, &[data(opcode, 1, 0), add(1)]);
            pair.run(START + 1 + HANDLER + 1);
            assert_eq!(pair.machines[0].cpu.register(EXCEPTIONS), 1, "{opcode:#x}");
            pair.compare_saved_states();
        }
    }
}

/// The scratchpad, the graphics memory and the shared RAM.
#[test]
fn each_memory_keeps_the_values() {
    for high in [0x0001, 0x0400, 0xBFD0] {
        for Kind { load, store, size } in KINDS {
            let program = [
                data(load, 1, 0),
                immediate(0x0F, 9, 0, high),
                data(store, 1, 0),
                data(load, 2, 0),
                data(store, 2, size as u16),
            ];
            let mut pair = pair(BOTH_ON, &program);
            pair.run(START + 5);
            pair.compare_saved_states();
        }
    }
}

/// The timer counts, so an access at the wrong time gives a different value.
#[test]
fn a_device_gets_its_time_before_an_access() {
    const TIMER: u32 = 0xBC60_0000;
    for Kind { load, store, .. } in KINDS.into_iter().filter(|kind| kind.size == 4) {
        let program = [add(1), add(1), data(load, 1, 0), add(1), data(store, 1, 0)];
        let mut pair = at(TIMER, &program);
        pair.run(START + 5);
        pair.compare_saved_states();
    }
}

/// The branch is a jump, or a likely branch that skips its slot.
#[test]
fn an_access_in_a_delay_slot() {
    const NOT_EQUAL_TO_ITSELF: u32 = 0x5400_0002;
    for Kind { load, store, .. } in KINDS {
        for branch in [jump(2, PROGRAM + 0x14), NOT_EQUAL_TO_ITSELF] {
            for opcode in [load, store] {
                let slot = data(opcode, 1, 0x20);
                let program = [data(load, 1, 0), branch, slot, add(1), add(2), add(4)];
                compare(BOTH_ON, &program);
            }
        }
    }
}

/// The data of the program are two versions of its last instruction.
#[test]
fn a_store_changes_the_next_instruction() {
    for Kind { load, store, .. } in KINDS {
        let changed = PROGRAM + 0x10;
        let program = [
            data(load, 1, 0),
            NOP,
            NOP,
            immediate(store, 1, 10, 0),
            add(1),
            NOP,
            NOP,
            NOP,
        ];
        let mut pair = pair(BOTH_ON, &program);
        pair.put(DATA, &[add(1), NOP, NOP, NOP]);
        pair.set(&[(10, changed)]);
        assert_eq!(pair.run(START + 5), 1);
        pair.put(DATA, &[add(5), NOP, NOP, NOP]);
        assert_eq!(pair.run_from(PROGRAM, 5), 6, "{store:#x}");
    }
}
