//! See docs/hardware/sysreg.md#the-chip-at-0x11800000

use psp_core::{
    debug_chip::DebugChip,
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
};

const ABSENT: Fault = Fault::Register {
    device: "chip at 0x11800000",
    offset: 0,
};

/// The IPL of 6.61 reads this number, and no console told us the value.
#[test]
fn the_number_of_the_chip_is_0_with_a_warning() {
    let mut chip = DebugChip::default();
    assert_eq!(chip.warnings(), []);
    assert_eq!(chip.read_narrow(0, Narrow::Bits16), Some(Ok(0)));
    let warnings = chip.warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].what, "invented the 16 bits at the offset");
    assert_eq!(warnings[0].value, 0);
}

#[test]
fn each_other_access_is_a_fault() {
    let mut chip = DebugChip::default();
    let mut memory = Memory::new([0; 0x1000]);
    assert_eq!(chip.read(0), Err(ABSENT));
    assert_eq!(chip.read_narrow(0, Narrow::Bits8), None);
    assert_eq!(chip.read_narrow(2, Narrow::Bits16), None);
    assert_eq!(chip.write(0, 0, &mut memory), Err(ABSENT));
    assert_eq!(chip.write_narrow(0, Narrow::Bits16, 0, &mut memory), None);
    assert_eq!(chip.warnings(), []);
}
