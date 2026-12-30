//! The second CPU writes a new instruction over a block of the main CPU. `writes.rs` has the same for
//! the DMA. See docs/jit.md#tests

use crate::{
    encode::{HALT, NOP, immediate, jump},
    pair::Pair,
};
use psp_core::{
    access::Access,
    address::{PhysAddr, VirtAddr},
};

/// The main CPU has a loop with one block in each of two pages.
const FIRST: u32 = 0x8840_0000;
const SECOND: u32 = 0x8850_0000;
const MEDIA_ENGINE_CODE: u32 = 0x8860_0000;
const ROUNDS: u32 = 20;
const STEPS: u64 = 5 * ROUNDS as u64;

const CLOCKS: PhysAddr = PhysAddr(0x1C10_0050);
const MEDIA_ENGINE_CLOCK: u32 = 1;
const VALUE: usize = 8;
const PLACE: usize = 9;

fn add(value: u16) -> u32 {
    immediate(0x09, 2, 2, value)
}

fn access(opcode: u32, register: usize) -> u32 {
    immediate(opcode, register as u32, PLACE as u32, 0)
}

/// The Media Engine starts to run this code in the next step.
fn start_media_engine(pair: &mut Pair, code: &[u32]) {
    pair.put(MEDIA_ENGINE_CODE, code);
    pair.each(|machine| {
        let cpu = &mut machine.media_engine.cpu;
        cpu.set_pc(VirtAddr(MEDIA_ENGINE_CODE));
        cpu.set_register(VALUE, add(30));
        cpu.set_register(PLACE, SECOND);
        machine.bus.write32(CLOCKS, MEDIA_ENGINE_CLOCK).unwrap();
    });
}

/// The loop of the main CPU continues during the work of the Media Engine and after it.
fn compare(code: &[u32]) {
    let mut pair = Pair::new(&[]);
    pair.put(FIRST, &[jump(2, SECOND), add(1)]);
    pair.put(SECOND, &[add(1), jump(2, FIRST), add(1)]);
    pair.set(&[(2, 0)]);
    assert_eq!(pair.run_from(FIRST, STEPS), 3 * ROUNDS);
    start_media_engine(&mut pair, code);
    let sum = pair.run(STEPS);
    assert!(sum > 20 * ROUNDS, "{code:x?}: {sum}");
    pair.set(&[(2, 0)]);
    assert_eq!(pair.run_from(FIRST, STEPS), 32 * ROUNDS, "{code:x?}");
}

/// The store comes at each place of the loop.
#[test]
fn a_store_of_the_second_cpu_changes_a_block() {
    for delay in 0..10 {
        let mut code = vec![NOP; delay];
        code.extend([access(0x2B, VALUE), HALT]);
        compare(&code);
    }
}

/// `sc` is not in the fast part of the interpreter, so it writes in a different way.
#[test]
fn a_conditional_store_of_the_second_cpu_changes_a_block() {
    compare(&[access(0x30, 10), access(0x38, VALUE), HALT]);
}
