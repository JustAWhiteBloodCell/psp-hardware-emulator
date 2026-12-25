//! The same code at more than one address, and code in different memories.

use crate::{
    encode::{NOP, immediate, special},
    pair::{CODE, DATA, Pair},
};
use psp_core::{access::Access, address::PhysAddr};

const RETURN: u32 = 0x03E0_0008;

fn add(value: u16) -> u32 {
    immediate(0x09, 2, 2, value)
}

/// The same bytes are at each of these addresses.
#[test]
fn a_change_shows_at_each_address_of_the_code() {
    const SEGMENTS: [u32; 4] = [0x0000_0000, 0x4000_0000, 0x8000_0000, 0xA000_0000];
    let place = CODE & 0x1FFF_FFFF;
    let mut pair = Pair::new(&[]);
    let mut value = 0;
    for changed in SEGMENTS {
        for run in SEGMENTS {
            value += 1;
            // `sw t0, 0(t1)` is in a different page than the code that it changes.
            pair.put(DATA + 0x1000, &[immediate(0x2B, 8, 9, 0), NOP]);
            pair.set(&[(2, 0), (8, add(value)), (9, changed | place)]);
            pair.run_from(DATA + 0x1000, 2);
            assert_eq!(pair.run_from(run | place, 1), value.into(), "{run:#x}");
        }
    }
}

/// Only the main RAM has decoded code.
#[test]
fn code_in_each_memory_sees_its_changes() {
    for place in [0x0001_0000, 0x0400_0000, 0x1FD0_0000, 0x09FF_F000] {
        let mut pair = Pair::new(&[]);
        for value in 1..4 {
            pair.set(&[(2, 0)]);
            pair.put(place, &[add(value), add(value), RETURN, NOP]);
            let sum = pair.run_from(0xA000_0000 | place, 2);
            assert_eq!(sum, 2 * u32::from(value), "{place:#x}");
        }
    }
}

/// There are fewer places for pages than this, so the pages replace each other. All pages use
/// the same words, so an old instruction can show in a new page.
#[test]
fn many_pages_of_code_replace_each_other() {
    const PAGES: u32 = 1300;
    let mut pair = Pair::new(&[]);
    let place = |page: u32| 0x8840_0000 + page * 0x1000;
    for page in 0..PAGES {
        pair.put(place(page), &[add(page as u16), add(page as u16)]);
    }
    for _ in 0..2 {
        for page in (0..PAGES).chain([0, PAGES - 1, 1]) {
            pair.set(&[(2, 0)]);
            assert_eq!(pair.run_from(place(page), 2), 2 * page, "page {page}");
        }
    }
}

/// An access that is not permitted gives an exception, which is not a part of the fast code.
#[test]
fn a_stop_has_the_same_place() {
    let bad_accesses = [
        (immediate(0x23, 2, 3, 0), DATA + 2),
        (immediate(0x29, 2, 3, 0), DATA + 1),
        (immediate(0x2B, 2, 3, 0), 0xBFC0_0000),
        (immediate(0x23, 2, 3, 0), 0xC000_0000),
        (immediate(0x23, 2, 3, 0), 0x0010_0000),
        (special(0x20, 2, 3, 3, 0), 0x7FFF_FFFF),
    ];
    for (instruction, value) in bad_accesses {
        let mut pair = Pair::new(&[add(1), add(1), instruction]);
        pair.set(&[(3, value)]);
        let [fast, slow] = &mut pair.machines;
        let mut step = 0;
        let stop = fast.run(&mut step, 10).unwrap_err();
        assert_eq!(step, 2, "{instruction:#x}");
        (0..step).for_each(|_| slow.step().unwrap());
        assert_eq!(slow.step().unwrap_err(), stop, "{instruction:#x}");
        assert_eq!(fast.cpu.register(2), slow.cpu.register(2));
    }
}

/// A read of a device in the middle of the code gives the exact time.
#[test]
fn a_device_gets_its_time_before_an_access() {
    const TIMER: u32 = 0xBC60_0000;
    let load = immediate(0x23, 5, 3, 0);
    let mut pair = Pair::new(&[add(1), add(1), load, add(1), load, add(1)]);
    pair.set(&[(3, TIMER)]);
    pair.run(6);
    let times = pair.machines.each_mut().map(|machine| {
        let at = PhysAddr(TIMER & 0x1FFF_FFFF);
        machine.bus.read32(at).unwrap()
    });
    assert_eq!(times[0], times[1]);
}
