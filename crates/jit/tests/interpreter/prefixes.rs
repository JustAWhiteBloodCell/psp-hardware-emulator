//! After each instruction of some groups, the machine code expects that the prefixes have no effect.
//! See docs/jit.md#vfpu

use crate::coprocessors::vfpu_program::{
    PREFIX_D, PREFIX_S, PREFIX_T, get_control, numbered_floats, set_control,
};
use psp_core::vfpu::Prefixes;

/// Bits 26 to 31 of the groups.
const GROUPS: [u32; 6] = [0x18, 0x19, 0x1B, 0x34, 0x37, 0x3C];
const LOADS_OF_A_NUMBER: u32 = 0x37;
/// The bits for one to four lanes.
const SIZES: [u32; 4] = [0, 1 << 7, 1 << 15, 1 << 15 | 1 << 7];
/// D and S. `vmtvc` has the number of a control register in D.
const REGISTERS: [u32; 6] = [0, 0x0400, 0x0004, 0x0403, 0x0408, 0x2420];
/// Each of them changes the sequence of two lanes, or keeps the old value of one lane.
const CHANGED: [u32; 3] = [0xE1, 0xE1, 0x100];

fn usual() -> [u32; 3] {
    let Prefixes { s, t, d } = Prefixes::default();
    [s.bits(), t.bits(), d.bits()]
}

/// All operations of the group, with each size and with some registers.
fn instructions(group: u32) -> impl Iterator<Item = u32> {
    // In this group, the other values of bits 24 and 25 set a prefix.
    let is_member = move |field: &u32| group != LOADS_OF_A_NUMBER || field >> 8 == 3;
    let fields = (0..1 << 10).filter(is_member);
    fields.flat_map(move |field| {
        let operation = group << 26 | field << 16;
        SIZES.into_iter().flat_map(move |size| {
            let one = move |registers| operation | size | registers;
            REGISTERS.into_iter().map(one)
        })
    })
}

#[test]
fn each_known_instruction_uses_up_the_prefixes() {
    const CONTROLS: [u32; 3] = [PREFIX_S, PREFIX_T, PREFIX_D];
    let usual = usual();
    let mut vfpu = numbered_floats();
    for group in GROUPS {
        let mut known = 0;
        for instruction in instructions(group) {
            // One bit for each changed prefix.
            for changed in 1..8_u32 {
                for (index, control) in CONTROLS.into_iter().enumerate() {
                    let is_changed = changed >> index & 1 != 0;
                    let values = if is_changed { CHANGED } else { usual };
                    set_control(&mut vfpu, control, values[index]);
                }
                if vfpu.try_execute(instruction, 0).is_some() {
                    known += 1;
                    let after = CONTROLS.map(|control| get_control(&mut vfpu, control));
                    assert_eq!(after, usual, "{instruction:#x}, prefixes {changed:#b}");
                }
            }
        }
        assert!(known > 0, "group {group:#x}");
    }
}
