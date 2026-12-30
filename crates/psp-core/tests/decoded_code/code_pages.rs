//! One run goes through more than one page of code. See docs/design.md#the-page-of-a-run

use crate::{
    coprocessors::{self, EPC, USER_PROGRAM},
    encode::{ERET, NOP, immediate, jump, mtc0, special},
    pair::{CODE, DATA, Pair},
};

/// The first address of the page that contains `CODE`.
const PAGE: u32 = CODE & !0xFFF;
const PAGE_SIZE: u32 = 0x1000;
/// An earlier version had fewer places for pages than this.
const PAGES: u32 = 700;
const MANY: u32 = 0x8840_0000;

fn add(value: u32) -> u32 {
    immediate(0x09, 2, 2, value as u16)
}

/// `sw` of register `from` to the address in register `to`.
fn store(from: u32, to: u32) -> u32 {
    immediate(0x2B, from, to, 0)
}

fn jump_to_register(register: u32) -> u32 {
    special(0x08, 0, register, 0, 0)
}

/// Each page adds its number and jumps to the next one. The last page jumps to `end`.
fn put_many_pages(pair: &mut Pair, end: u32) {
    for page in 0..PAGES {
        let at = MANY + page * PAGE_SIZE;
        let next = if page + 1 == PAGES {
            end
        } else {
            at + PAGE_SIZE
        };
        pair.put(at, &[add(page), jump(2, next), add(1)]);
    }
}

const SUM_OF_PAGES: u32 = PAGES * (PAGES - 1) / 2 + PAGES;
const STEPS_OF_PAGES: u64 = 3 * PAGES as u64;

/// The first round runs the old instructions, so they are in the decoded code.
#[test]
fn a_store_changes_its_own_page() {
    let start = PAGE + 0xF00;
    let last = PAGE + 0xFFC;
    for place in [start + 8, start + 12, last] {
        let mut pair = Pair::new(&[]);
        let code = [add(1), store(8, 9), add(2), add(4), jump(2, last), NOP];
        pair.put(start, &code);
        pair.put(last, &[add(8), jump(2, start), NOP]);
        pair.set(&[(8, add(0x100)), (9, place)]);
        assert!(pair.run_from(start, 3 * 9) >= 0x200, "{place:#x}");
    }
}

/// The page ends between the jump and its slot, before the jump or after the slot.
#[test]
fn a_jump_and_its_slot_at_the_end_of_a_page() {
    const TARGET: u32 = PAGE + 0x2400;
    let likely = |opcode, first| immediate(opcode, first, 0, 0x100);
    for jump in [
        jump(2, TARGET),
        jump(3, TARGET),
        likely(0x14, 3),
        likely(0x15, 3),
    ] {
        for at in [0xFF4, 0xFF8, 0xFFC, 0x1000] {
            let mut pair = Pair::new(&[]);
            pair.put(PAGE + at, &[jump, add(1), add(2), add(4)]);
            pair.put(TARGET, &[add(8); 0x20]);
            pair.put(PAGE + at + 0x404, &[add(16); 8]);
            for steps in [1, 2, 3, 7] {
                pair.set(&[(2, 0)]);
                pair.run_from(PAGE + at, steps);
            }
        }
    }
}

#[test]
fn code_at_the_end_of_the_main_ram() {
    const LAST: u32 = 0x89FF_FFFC;
    let mut pair = Pair::new(&[]);
    pair.put(LAST - 8, &[add(1), jump(2, LAST - 8), add(2)]);
    assert_eq!(pair.run_from(LAST - 8, 9), 9);
    pair.put(LAST - 8, &[add(1), add(1), add(2)]);
    pair.each(|machine| machine.cpu.set_pc(psp_core::address::VirtAddr(LAST - 8)));
    let [fast, slow] = &mut pair.machines;
    let mut step = 0;
    let stop = fast.run(&mut step, 10).unwrap_err();
    assert_eq!(step, 3);
    (0..step).for_each(|_| slow.step().unwrap());
    assert_eq!(slow.step().unwrap_err(), stop);
}

/// Each jump changes the segment, and a store through a different segment changes the code.
#[test]
fn a_jump_to_the_same_page_in_a_different_segment() {
    const SEGMENTS: [u32; 4] = [0, 0x4000_0000, 0x8000_0000, 0xA000_0000];
    let page = PAGE & 0x1FFF_FFFF;
    for first in SEGMENTS {
        for second in SEGMENTS {
            let mut pair = Pair::new(&[]);
            pair.put(page, &[add(1), jump_to_register(6), store(8, 9)]);
            pair.put(page + 0x10, &[add(2), jump_to_register(7), add(4)]);
            pair.set(&[(6, second | page | 0x10), (7, first | page)]);
            pair.set(&[(8, add(0x100)), (9, first | page | 0x10)]);
            pair.run_from(first | page, 2 + 6 * 2);
        }
    }
}

/// The target has the same place in its page as the instruction after the jump.
#[test]
fn a_jump_to_the_same_place_of_a_different_page() {
    let mut pair = Pair::new(&[]);
    for page in 0..4 {
        let next = PAGE + 0x10_0000 * ((page + 1) % 4) + 0x8;
        let code = [NOP, NOP, add(1 << (4 * page)), jump(2, next), NOP];
        pair.put(PAGE + 0x10_0000 * page, &code);
    }
    assert_eq!(pair.run_from(PAGE + 8, 3 * 8), 0x2222);
}

/// The address for the kernel is the same page, and a user program has no permission for it. The
/// target already ran at its user address, so its decoded instruction is there.
#[test]
fn a_user_program_jumps_to_the_kernel_address_of_its_page() {
    let user = (PAGE & 0x1FFF_FFFF) + 0x800;
    let target = 0xC;
    let mut pair = coprocessors::pair(USER_PROGRAM, &[mtc0(5, EPC), ERET]);
    pair.put(user, &[add(1), jump_to_register(6), add(2)]);
    pair.put(user + target, &[add(4), jump_to_register(7), NOP]);
    pair.set(&[(5, user + target), (6, PAGE + 0x800 + target), (7, user)]);
    pair.run(4 + 2);
    // The two jumps are in the same run. Then there are only exceptions.
    assert_eq!(pair.run(6 + 20), 1 + 2 + 4);
    assert_ne!(pair.machines[0].cpu.register(20), 0, "exceptions");
}

/// In an earlier version, page 0 left during the run, because the other pages needed its place.
#[test]
fn pages_replace_each_other_in_one_run() {
    let mut pair = Pair::new(&[]);
    put_many_pages(&mut pair, MANY);
    let sum = pair.run_from(MANY, 2 * STEPS_OF_PAGES + 1);
    assert_eq!(sum, 2 * SUM_OF_PAGES);
}

/// The store writes to a page without decoded code.
#[test]
fn a_page_comes_back_with_changed_code() {
    let mut pair = Pair::new(&[]);
    put_many_pages(&mut pair, PAGE);
    pair.put(PAGE, &[store(8, 9), jump(2, MANY), NOP]);
    pair.set(&[(8, add(0x4000)), (9, MANY)]);
    let sum = pair.run_from(MANY, STEPS_OF_PAGES + 3 + 1);
    assert_eq!(sum, SUM_OF_PAGES + 0x4000);
}

/// The page of address 0 has a place in the decoded code, but these addresses give an exception.
#[test]
fn an_address_that_is_not_aligned_has_no_instruction() {
    for at in [1, 2, 3, CODE + 2, DATA + 1] {
        let mut pair = coprocessors::pair(0, &[add(1), add(1), add(1)]);
        pair.run(8);
        pair.run_from(at, 6);
        assert_ne!(pair.machines[0].cpu.register(20), 0, "{at:#x}");
    }
}
