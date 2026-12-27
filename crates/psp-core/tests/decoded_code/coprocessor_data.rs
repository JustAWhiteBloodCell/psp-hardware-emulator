//! Loads and stores of the FPU and the VFPU. The fast part does the usual cases, and `step` does
//! the others.

use crate::{
    coprocessors::{BOTH_ON, LV_Q, LV_S, LWC1, SV_Q, SV_S, SWC1, compare, data, pair},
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

const KINDS: [Kind; 3] = [
    Kind {
        load: LWC1,
        store: SWC1,
        size: 4,
    },
    Kind {
        load: LV_S,
        store: SV_S,
        size: 4,
    },
    Kind {
        load: LV_Q,
        store: SV_Q,
        size: 16,
    },
];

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

/// The low bits of the offset are a part of the number of the register.
#[test]
fn each_register_of_the_vfpu() {
    for (load, store, numbers, size) in [(LV_S, SV_S, 128, 4), (LV_Q, SV_Q, 64, 16)] {
        let access = |opcode, number: u32, offset| {
            let part = (number >> 5) as u16;
            data(opcode, number & 0x1F, offset | part)
        };
        let loads = (0..numbers).map(|number| (number, (number * size % 32) as u16));
        let loads = loads.map(|(number, offset)| access(load, number, offset));
        let stores = (0..numbers).map(|number| (number, (number * size) as u16 + 0x100));
        let stores = stores.map(|(number, offset)| access(store, number, offset));
        // The second loads use the results, so each register gets a different value.
        let again = (0..numbers).map(|number| access(load, number, (number * size) as u16));
        let program: Vec<u32> = loads.chain(stores).chain(again).collect();
        let mut pair = pair(BOTH_ON, &program);
        let words: Vec<u32> = (0..256).map(|word| word * 0x0101_0101).collect();
        pair.put(DATA, &words);
        pair.run(START + program.len() as u64);
        pair.compare_saved_states();
    }
}

/// `lv.q` with bit 1 is not known, so the machine stops before a change.
#[test]
fn an_unknown_load_stops_the_machine() {
    let mut pair = pair(BOTH_ON, &[data(LV_Q, 1, 2)]);
    let [fast, slow] = &mut pair.machines;
    let mut step = 0;
    let stop = fast.run(&mut step, 50).unwrap_err();
    assert_eq!(step, START);
    (0..step).for_each(|_| slow.step().unwrap());
    assert_eq!(slow.step().unwrap_err(), stop);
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
