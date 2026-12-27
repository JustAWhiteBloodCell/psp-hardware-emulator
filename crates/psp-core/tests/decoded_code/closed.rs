//! The decoded code while a different part has newer data. The part here is invented.
//! See docs/design.md#closed-graphics-memory

use crate::{
    encode::{immediate, mtc0},
    pair::{CODE, DATA, Pair},
};
use psp_core::{address::PhysAddr, closed_memory::NewerData, fault::Fault, memory::Memory};
use std::{cell::RefCell, ops::Range, rc::Rc};

const START: u32 = 0x0400_0000;
/// `addiu v0, v0, 7`
const ADD: u32 = 0x2442_0007;
const LBU: u32 = 0x24;
const LHU: u32 = 0x25;
const LW: u32 = 0x23;
const SB: u32 = 0x28;
const SH: u32 = 0x29;
const SW: u32 = 0x2B;
const LV_Q: u32 = 0x36;
const SV_Q: u32 = 0x3E;
const STATUS: u32 = 12;
const VFPU_ON: u32 = 1 << 30;

/// Fills 16 bytes at the start of the graphics memory with instructions.
struct Part;

impl NewerData for Part {
    fn write_back(&mut self, _: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        for at in (START..START + 16).step_by(4) {
            memory.write(PhysAddr(at), ADD.to_le_bytes())?;
        }
        Ok(())
    }
}

/// Register 3 has the address of the closed memory, and register 9 has that of the data.
fn closed(program: &[u32]) -> Pair {
    let mut pair = Pair::new(program);
    pair.put(DATA, &[1, 2, 3, 4]);
    let addresses = [(3, 0xA000_0000 | START), (9, DATA)];
    pair.set(&[(2, 0), (4, 0x0506_0708), (5, VFPU_ON)]);
    pair.set(&addresses);
    pair.each(|machine| {
        let area = START.into()..(START + 16).into();
        machine
            .bus
            .memory
            .close([area], Rc::new(RefCell::new(Part)));
    });
    pair
}

/// The two machines opened the memory this number of times.
fn assert_openings(pair: &Pair, expected: u64, name: &str) {
    for machine in &pair.machines {
        assert_eq!(machine.bus.memory.openings(), expected, "{name}");
    }
}

fn assert_words(pair: &Pair, at: u32, expected: [u32; 4], name: &str) {
    for machine in &pair.machines {
        let bytes = machine.bus.memory.slice(PhysAddr(at & 0x1FFF_FFFF), 16);
        let expected = expected.map(u32::to_le_bytes);
        assert_eq!(bytes, Ok(expected.as_flattened()), "{name}");
    }
}

#[test]
fn a_load_gets_the_new_bytes() {
    for (name, opcode, expected) in [("lbu", LBU, 7), ("lhu", LHU, 7), ("lw", LW, ADD)] {
        let mut pair = closed(&[immediate(opcode, 2, 3, 0), ADD]);
        assert_eq!(pair.run(2), expected + 7, "{name}");
        assert_openings(&pair, 1, name);
    }
}

#[test]
fn a_store_comes_after_the_new_bytes() {
    let stores = [
        ("sb", SB, 0x2442_0008),
        ("sh", SH, 0x2442_0708),
        ("sw", SW, 0x0506_0708),
    ];
    for (name, opcode, expected) in stores {
        let mut pair = closed(&[immediate(opcode, 4, 3, 0), ADD]);
        assert_eq!(pair.run(2), 7, "{name}");
        assert_words(&pair, START, [expected, ADD, ADD, ADD], name);
        assert_openings(&pair, 1, name);
    }
}

#[test]
fn an_access_with_128_bits_opens_the_memory() {
    let copies = [
        ("lv.q", 3, 9, DATA, [ADD; 4]),
        ("sv.q", 9, 3, START, [1, 2, 3, 4]),
    ];
    for (name, from, to, result, expected) in copies {
        let load = immediate(LV_Q, 0, from, 0);
        let store = immediate(SV_Q, 0, to, 0);
        let mut pair = closed(&[mtc0(5, STATUS), load, store]);
        pair.run(3);
        assert_openings(&pair, 1, name);
        assert_words(&pair, result, expected, name);
    }
}

/// The part writes new instructions over the old ones, which are 0.
#[test]
fn code_in_the_closed_memory_is_the_new_code() {
    let mut pair = closed(&[]);
    assert_eq!(pair.run_from(0xA000_0000 | START, 3), 21);
    assert_openings(&pair, 1, "code");
}

#[test]
fn code_in_the_main_ram_keeps_the_memory_closed() {
    let mut pair = closed(&[ADD, immediate(SW, 4, 9, 0), immediate(LW, 2, 9, 0), ADD]);
    assert_eq!(pair.run_from(CODE, 4), 0x0506_070F);
    assert_openings(&pair, 0, "main RAM");
}
