//! `lwl`, `lwr`, `swl`, `swr`, the operations with bits, and the skipped slot of a likely branch.

use crate::{
    coprocessors::{self, EPC, USER_PROGRAM},
    encode::{ERET, NOP, immediate, jump, mtc0, special},
    pair::{CODE, DATA, Pair},
};
use psp_core::address::VirtAddr;

const LW: u32 = 0x23;
const LWL: u32 = 0x22;
const LWR: u32 = 0x26;
const SWL: u32 = 0x2A;
const SWR: u32 = 0x2E;
const VALUES: [u32; 6] = [0, 1, 0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFFF, 0x1234_80F5];

fn add(value: u16) -> u32 {
    immediate(0x09, 2, 2, value)
}

/// Runs from `CODE` until the last step or a stop. The two machines must agree. Gives the steps.
fn run_to_stop(pair: &mut Pair, steps: u64, name: &str) -> u64 {
    pair.each(|machine| machine.cpu.set_pc(VirtAddr(CODE)));
    let [fast, slow] = &mut pair.machines;
    let mut done = 0;
    let fast_stop = fast.run(&mut done, steps).err();
    let slow_stop = (0..steps).find_map(|_| slow.step().err());
    assert_eq!(fast_stop, slow_stop, "{name}");
    for register in 0..32 {
        let [fast, slow] = [&*fast, &*slow].map(|machine| machine.cpu.register(register));
        assert_eq!(fast, slow, "{name}, register {register}");
    }
    done
}

/// All positions, sizes and functions. Some of them are not known and stop the machine.
#[test]
fn each_operation_with_bits() {
    let mut pair = Pair::new(&[]);
    let mut counts = [0; 2];
    for function in [0x00, 0x04, 0x20, 0x24, 0x3F] {
        for fields in 0..1 << 10 {
            let (rd, shift) = (fields >> 5, fields & 0x1F);
            let instruction = 0x1F << 26 | 3 << 21 | 4 << 16 | rd << 11 | shift << 6 | function;
            pair.put(CODE, &[instruction]);
            let value = |step: u32| VALUES[((fields + step * function) % 6) as usize];
            pair.set(&[(3, value(1)), (4, value(2)), (9, DATA)]);
            let done = run_to_stop(&mut pair, 1, &format!("{instruction:#x}"));
            counts[done as usize] += 1;
        }
    }
    assert!(counts.iter().all(|&count| count > 500), "{counts:?}");
}

/// The access is at each byte of two words, at the ends of the main RAM, in the ROM, in a device
/// and at addresses without memory.
#[test]
fn an_access_to_a_part_of_a_word() {
    const TIMER: u32 = 0xBC60_0000;
    let places = [DATA, 0x8800_0000, 0x89FF_FFFC, 0x8A00_0000, 0x87FF_FFFC];
    let places = places
        .into_iter()
        .chain([0xBFC0_0000, 0xBC10_0000, TIMER, 0xC000_0000, 0]);
    let mut pair = Pair::new(&[]);
    for place in places.chain([0x0001_0000, 0x0400_0010]) {
        for opcode in [LWL, LWR, SWL, SWR] {
            for offset in 0..8 {
                let read = immediate(LW, 5, 3, offset & 4);
                pair.put(CODE, &[immediate(opcode, 2, 3, offset), read, add(1)]);
                pair.put(DATA, &[0x8091_A2F3, 0x0102_0304]);
                pair.set(&[(2, 0x1122_3344), (3, place)]);
                let name = format!("{opcode:#x} at {place:#x} + {offset}");
                run_to_stop(&mut pair, 3, &name);
            }
        }
        pair.compare_saved_states();
    }
}

/// A user program has no permission for the addresses of the kernel.
#[test]
fn a_user_program_uses_a_part_of_a_word() {
    let access = |opcode, base| immediate(opcode, 2, base, 1);
    let program = [LWL, LWR, SWL, SWR].map(|opcode| [access(opcode, 9), access(opcode, 8)]);
    let user = DATA & 0x1FFF_FFFF;
    let code = user + 0x2000;
    let mut pair = coprocessors::pair(USER_PROGRAM, &[mtc0(5, EPC), ERET]);
    pair.put(code, &program.concat());
    pair.set(&[(2, 0x1122_3344), (5, code), (8, user)]);
    // Each exception adds the 6 instructions of the handler.
    pair.run(4 + 2 + 8 + 4 * 6);
    assert_eq!(pair.machines[0].cpu.register(20), 4, "exceptions");
}

/// The store writes a part of the next instruction.
#[test]
fn a_store_of_a_part_changes_the_code() {
    for (opcode, offset) in [(SWL, 0), (SWL, 1), (SWR, 0), (SWR, 1)] {
        let mut pair = Pair::new(&[]);
        let code = [immediate(opcode, 8, 9, offset), add(1), jump(2, CODE), NOP];
        pair.put(CODE, &code);
        // The new number is 0x65 or 0x6501. `swl` writes the high bytes of the register.
        let new = if opcode == SWL {
            0x0065_0000 << (8 - 8 * offset)
        } else {
            add(0x6501) >> (8 * offset)
        };
        pair.set(&[(8, new), (9, CODE + 4)]);
        pair.run_from(CODE + 4, 1);
        pair.run_from(CODE, 9);
    }
}

/// A likely branch that is not taken. Only a jump has an effect in its slot.
#[test]
fn each_instruction_in_a_skipped_slot() {
    const TARGET: u32 = CODE + 0x18;
    // The branch, its slot at the start of a new page, or the two in the middle of a page.
    for at in [CODE + 0x100, (CODE | 0xFFF) - 3] {
        let slots = [
            add(1),
            NOP,
            jump(2, TARGET),
            jump(3, TARGET),
            special(0x08, 0, 6, 0, 0),
            special(0x09, 7, 6, 0, 0),
            immediate(0x23, 2, 0, 1),
            immediate(0x2B, 2, 9, 0),
            immediate(0x04, 0, 0, 4),
            immediate(0x14, 0, 5, 4),
            special(0x0C, 0, 0, 0, 0),
            0x7C00_0000,
            0x6001_8280,
            0xFFFF_FFFF,
        ];
        for slot in slots {
            let mut pair = Pair::new(&[]);
            pair.put(TARGET, &[add(0x100), add(0x200), add(0x400)]);
            // `bnel $0, $0`
            pair.put(
                at,
                &[
                    immediate(0x15, 0, 0, 3),
                    slot,
                    add(2),
                    add(4),
                    add(8),
                    add(16),
                ],
            );
            pair.set(&[(5, 1), (6, TARGET), (9, DATA)]);
            for steps in [1, 1, 1, 2] {
                pair.run(0);
                if steps == 1 && pair.machines[0].cpu.pc() == VirtAddr(CODE) {
                    pair.each(|machine| machine.cpu.set_pc(VirtAddr(at)));
                }
                pair.run(steps);
            }
            pair.set(&[(2, 0), (31, 0), (7, 0)]);
            pair.run_from(at, 5);
            pair.compare_saved_states();
        }
    }
}
