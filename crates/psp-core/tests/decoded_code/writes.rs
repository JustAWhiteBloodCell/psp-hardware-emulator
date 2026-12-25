//! Each way to change code that ran before. The new code must run.

use crate::{
    encode::{NOP, immediate, jump, special},
    pair::{CODE, DATA, Pair, machine},
};
use psp_core::{access::Access, address::PhysAddr, saved_state::Origin};

fn add(value: u16) -> u32 {
    immediate(0x09, 2, 2, value)
}

fn physical(at: u32) -> PhysAddr {
    PhysAddr(at & 0x1FFF_FFFF)
}

/// The code changes its first instruction, and jumps to it again.
#[test]
fn a_store_of_each_size_changes_the_code() {
    // The opcode, the offset, the value and the new operand of `addiu $2, $2, 1`.
    let stores = [
        ("sb", 0x28, 0, 0x07, 0x0007),
        ("sb in the second byte", 0x28, 1, 0x07, 0x0701),
        ("sh", 0x29, 0, 0x1234, 0x1234),
        ("sw", 0x2B, 0, add(0x4321), 0x4321),
        ("sc", 0x38, 0, add(0x4321), 0x4321),
        ("swl", 0x2A, 1, 0x0007_0000, 0x0007),
        ("swr", 0x2E, 0, add(0x0077), 0x0077),
    ];
    for (name, opcode, offset, value, operand) in stores {
        // `ll` makes `sc` store.
        let code = [
            add(1),
            immediate(0x30, 10, 9, 0),
            immediate(opcode, 8, 9, offset),
            jump(2, CODE),
            NOP,
        ];
        let mut pair = Pair::new(&code);
        pair.set(&[(2, 0), (8, value), (9, CODE)]);
        assert_eq!(pair.run(6), 1 + operand, "{name}");
    }
}

#[test]
fn a_store_changes_the_next_instruction() {
    let code = [immediate(0x2B, 8, 9, 0), add(1), jump(2, CODE), NOP];
    let mut pair = Pair::new(&code);
    pair.set(&[(2, 0), (8, add(1)), (9, CODE + 4)]);
    assert_eq!(pair.run(4), 1);
    pair.set(&[(8, add(5))]);
    assert_eq!(pair.run(4), 6);
}

/// The next instruction after the delay slot is the target of the branch.
#[test]
fn a_store_in_a_delay_slot_changes_the_next_instruction() {
    let target = CODE + 0x10;
    let code = [
        jump(2, target),
        immediate(0x2B, 8, 9, 0),
        NOP,
        NOP,
        add(1),
        jump(2, CODE),
        NOP,
    ];
    let mut pair = Pair::new(&code);
    pair.set(&[(2, 0), (8, add(1)), (9, target)]);
    assert_eq!(pair.run(5), 1);
    pair.set(&[(8, add(5))]);
    assert_eq!(pair.run(5), 6);
}

/// The devices write in this way. The bytes are in two pages.
#[test]
fn a_write_over_the_limit_of_two_pages_changes_both() {
    let place = 0x8800_1FF8;
    let mut pair = Pair::new(&[]);
    pair.put(place, &[add(1); 4]);
    assert_eq!(pair.run_from(place, 4), 4);
    pair.each(|machine| {
        let bytes = [add(0x10), add(0x100)].map(u32::to_le_bytes).concat();
        let memory = &mut machine.bus.memory;
        let place = memory.slice_mut(physical(place + 4), 8).unwrap();
        place.copy_from_slice(&bytes);
    });
    pair.set(&[(2, 0)]);
    assert_eq!(pair.run_from(place, 4), 0x112);
}

/// `Memory::write` permits each size, so one write can contain some instructions.
#[test]
fn a_write_of_four_words_changes_each_of_them() {
    let place = 0x8800_2010;
    let mut pair = Pair::new(&[]);
    pair.put(place, &[add(1); 4]);
    assert_eq!(pair.run_from(place, 4), 4);
    let code = [add(0x10), add(0x20), add(0x40), add(0x80)];
    let code = code.map(u128::from).into_iter().rev();
    let code = code.fold(0, |all, word| all << 32 | word).to_le_bytes();
    pair.each(|machine| machine.bus.memory.write(physical(place), code).unwrap());
    pair.set(&[(2, 0)]);
    assert_eq!(pair.run_from(place, 4), 0xF0);
}

/// The CPU starts the DMA channel that copies memory.
#[test]
fn a_dma_copy_changes_the_code() {
    const DMA: u32 = 0xBC80_01C0;
    // 4 words, both addresses increase, and an interrupt at the end.
    const CONTROL: u32 = 0x8C00_0000 | 2 << 21 | 2 << 18 | 4;
    const START: u32 = 0xC001;
    let mut pair = Pair::new(&[add(1); 4]);
    assert_eq!(pair.run(4), 4);
    pair.put(DATA, &[add(0x20); 4]);
    let store = |register, offset| immediate(0x2B, register, 9, offset);
    let start = DATA + 0x1000;
    let code = [
        store(8, 0),
        store(10, 4),
        store(0, 8),
        store(11, 12),
        store(12, 16),
    ];
    pair.put(start, &code);
    pair.put(start + 0x14, &[jump(2, CODE), NOP]);
    let addresses = [physical(DATA).0, physical(CODE).0];
    pair.set(&[(2, 0), (8, addresses[0]), (9, DMA), (10, addresses[1])]);
    pair.set(&[(11, CONTROL), (12, START)]);
    assert_eq!(pair.run_from(start, 11), 0x80);
}

#[test]
fn a_loaded_state_changes_the_code() {
    let origin = Origin::new(b"the ROM", b"the image");
    let mut other = machine();
    other.bus.write32(physical(CODE), add(0x30)).unwrap();
    let bytes = other.save_state(&origin, 0).unwrap();
    let mut pair = Pair::new(&[add(1)]);
    assert_eq!(pair.run(1), 1);
    pair.machines = pair
        .machines
        .map(|machine| machine.load_state(&origin, &bytes).unwrap().machine);
    pair.set(&[(2, 0)]);
    assert_eq!(pair.run_from(CODE, 1), 0x30);
}

/// A save does not change the code, and the run continues.
#[test]
fn a_save_changes_nothing() {
    let mut pair = Pair::new(&[add(1), special(0x21, 2, 2, 2, 0), jump(2, CODE), NOP]);
    pair.run(7);
    pair.compare_saved_states();
    pair.run(9);
}
