//! See docs/hardware/graphics-memory.md#second-range.

use psp_core::{address::PhysAddr, graphics_memory::Width};
use std::ops::Range;

const START: u32 = 0x0400_0000;
const RANGE: u32 = 0x0020_0000;
/// The register has half of the width.
const WIDTHS: [Width; 5] = [
    Width::OFF,
    Width::from_register(0x100).unwrap(),
    Width::from_register(0x200).unwrap(),
    Width::from_register(0x400).unwrap(),
    Width::from_register(0x800).unwrap(),
];
/// The program of the console wrote with this width.
const WIDTH_400: Width = WIDTHS[2];

fn place(width: Width, range: u32, offset: u32) -> u32 {
    let at = PhysAddr(START + range * RANGE + offset);
    width.place(at).unwrap().0 - START
}

#[test]
fn a_register_value_without_a_width_is_nothing() {
    for value in [1, 0x80, 0x300, 0x1000, u32::MAX] {
        assert_eq!(Width::from_register(value), None, "{value:#x}");
    }
}

/// The table in the section about the rotation.
#[test]
fn the_ranges_show_the_places_of_the_page() {
    let offsets = [0, 0x20, 0x40, 0x200, 0x400];
    let cases = [
        (Width::OFF, 1, [0x600, 0x620, 0x640, 0x400, 0x200]),
        (Width::OFF, 3, [0x600, 0x620, 0x640, 0x200, 0x400]),
        (WIDTH_400, 1, [0x2040, 0x2060, 0x2000, 0x2240, 0x2440]),
        (WIDTH_400, 3, [0x2040, 0x2000, 0x20C0, 0x2060, 0x2440]),
    ];
    for (width, range, expected) in cases {
        let places = offsets.map(|offset| place(width, range, offset));
        assert_eq!(places, expected, "{width:?}, range {range}");
    }
}

/// Source [5] of the page gives the bits that the second range changes, for each width.
#[test]
fn the_second_range_changes_two_bits() {
    let bits = [0x600, 0x1040, 0x2040, 0x4040, 0x8040];
    for (width, bits) in WIDTHS.into_iter().zip(bits) {
        for offset in (0..RANGE).step_by(0x7FF) {
            assert_eq!(place(width, 1, offset), offset ^ bits, "{width:?}");
        }
    }
}

#[test]
fn the_first_and_the_third_range_change_nothing() {
    for width in WIDTHS {
        for offset in [0, 0x20, 0x1234, RANGE - 1] {
            assert_eq!(place(width, 0, offset), offset);
            assert_eq!(place(width, 2, offset), offset);
        }
    }
}

/// The bytes of a unit stay together, and each byte is in the range one time.
#[test]
fn each_range_shows_each_byte_one_time() {
    for width in WIDTHS {
        for range in 0..4 {
            let mut is_shown = vec![false; (RANGE / Width::UNIT) as usize];
            for unit in (0..RANGE).step_by(Width::UNIT as usize) {
                let first = place(width, range, unit);
                let last = place(width, range, unit + Width::UNIT - 1);
                assert_eq!(first % Width::UNIT, 0);
                assert_eq!(last, first + Width::UNIT - 1);
                is_shown[(first / Width::UNIT) as usize] = true;
            }
            assert!(!is_shown.contains(&false), "{width:?}, range {range}");
        }
    }
}

#[test]
fn an_address_outside_the_ranges_has_no_place() {
    for at in [0, START - 1, START + 4 * RANGE, 0x0800_0000] {
        assert_eq!(WIDTH_400.place(PhysAddr(at)), None, "{at:#x}");
    }
}

fn areas(width: Width, addresses: Range<u64>) -> Vec<Range<u64>> {
    width.areas(&addresses).collect()
}

fn range(start: u32, end: u32) -> Range<u64> {
    start.into()..end.into()
}

/// The page tells how large a block is.
#[test]
fn an_area_in_a_changed_range_has_complete_blocks() {
    for (width, block) in WIDTHS
        .into_iter()
        .zip([0x800, 0x2000, 0x4000, 0x8000, 0x1_0000])
    {
        for number in [1, 3] {
            let at = START + number * RANGE + block + 0x20;
            let expected = range(START + block, START + 2 * block);
            assert_eq!(areas(width, range(at, at + 4)), [expected], "{width:?}");
        }
        for number in [0, 2] {
            let at = START + number * RANGE + 0x20;
            let expected = range(START + 0x20, START + 0x24);
            assert_eq!(areas(width, range(at, at + 4)), [expected], "{width:?}");
        }
    }
}

#[test]
fn addresses_in_two_ranges_have_two_areas() {
    let end = START + RANGE;
    let expected = [range(end - 16, end), range(START, START + 0x4000)];
    assert_eq!(areas(WIDTH_400, range(end - 16, end + 16)), expected);
    assert_eq!(areas(WIDTH_400, range(START - 16, START)), []);
    assert_eq!(areas(WIDTH_400, range(START, START)), []);
}
