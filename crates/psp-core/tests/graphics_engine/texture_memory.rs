//! See docs/hardware/graphics-memory.md#second-range.

use psp_core::{address::PhysAddr, fault::Fault, graphics_engine::texture_memory, memory::Memory};

const END: u32 = 0x0420_0000;
const START: u32 = 0x0400_0000;
/// The end of the fourth range.
const LAST_END: u32 = 0x0480_0000;

/// Each 256 bytes have their number.
fn memory() -> Memory {
    let mut memory = Memory::new([0; 0x1000]);
    let bytes = memory.slice_mut(PhysAddr(START), 0x20_0000).unwrap();
    for (number, part) in bytes.as_chunks_mut::<256>().0.iter_mut().enumerate() {
        part.fill(number as u8);
    }
    memory
}

#[test]
fn the_memory_is_the_same_before_its_end() {
    let memory = memory();
    let bytes = texture_memory::read(&memory, PhysAddr(END - 512), 512).unwrap();
    assert_eq!(*bytes, [[0xFE; 256], [0xFF; 256]].concat());
}

#[test]
fn the_second_range_has_two_changed_address_bits() {
    let memory = memory();
    let bytes = texture_memory::read(&memory, PhysAddr(END - 256), 256 * 9).unwrap();
    let numbers: Vec<u8> = bytes.iter().step_by(256).copied().collect();
    assert_eq!(numbers, [0xFF, 6, 7, 4, 5, 2, 3, 0, 1]);
}

#[test]
fn an_address_that_we_do_not_know_is_a_fault() {
    let memory = memory();
    for (at, size) in [
        (LAST_END - 16, 17),
        (LAST_END, 16),
        (0x0A00_0000 - 16, 32),
        (0x0001_4000 - 16, 32),
    ] {
        let fault = Fault::Unmapped(PhysAddr(at));
        let result = texture_memory::read(&memory, PhysAddr(at), size);
        assert_eq!(result.unwrap_err(), fault, "{at:#x}");
    }
}
