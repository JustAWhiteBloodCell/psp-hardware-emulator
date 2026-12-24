use psp_core::{
    address::{PhysAddr, VirtAddr},
    cpu::{Exception, StopCause},
    fault::Fault,
};

use crate::{
    encode::immediate,
    machine::{DATA, Machine},
};

const FIRST: u32 = 0x4433_2211;
const SECOND: u32 = 0x8877_6655;
const REGISTER: u32 = 0x0F0E_0D0C;

/// Uses `$1` for the data and `$2` for the address.
fn access(opcode: u32, value: u32, offset: i16) -> Machine {
    let program = [immediate(opcode, 1, 2, offset as u16)];
    let mut machine = Machine::new(&program).with(&[(1, value), (2, DATA)]);
    machine.store(DATA, FIRST);
    machine.store(DATA + 4, SECOND);
    machine
}

fn load(opcode: u32, offset: i16) -> u32 {
    access(opcode, REGISTER, offset).run(1).cpu.register(1)
}

fn store(opcode: u32, offset: i16) -> u32 {
    access(opcode, 0x1234_5678, offset).run(1).load(DATA)
}

#[test]
fn loads() {
    assert_eq!(load(0x23, 4), SECOND, "lw");
    assert_eq!(load(0x20, 7), 0xFFFF_FF88, "lb");
    assert_eq!(load(0x24, 7), 0x88, "lbu");
    assert_eq!(load(0x21, 6), 0xFFFF_8877, "lh");
    assert_eq!(load(0x25, 6), 0x8877, "lhu");
}

#[test]
fn stores() {
    assert_eq!(store(0x2B, 0), 0x1234_5678, "sw");
    assert_eq!(store(0x28, 1), 0x4433_7811, "sb");
    assert_eq!(store(0x29, 2), 0x5678_2211, "sh");
}

#[test]
fn the_offset_has_a_sign() {
    let program = [immediate(0x23, 1, 2, -4i16 as u16)];
    let mut machine = Machine::new(&program).with(&[(2, DATA + 4)]);
    machine.store(DATA, FIRST);
    assert_eq!(machine.run(1).cpu.register(1), FIRST);
}

#[test]
fn load_parts_of_a_word() {
    let left = [0x110E_0D0C, 0x2211_0D0C, 0x3322_110C, FIRST];
    let right = [FIRST, 0x0F44_3322, 0x0F0E_4433, 0x0F0E_0D44];
    for offset in 0..4 {
        let index = offset as usize;
        assert_eq!(load(0x22, offset), left[index], "lwl {offset}");
        assert_eq!(load(0x26, offset), right[index], "lwr {offset}");
    }
}

#[test]
fn store_parts_of_a_word() {
    let left = [0x4433_2212, 0x4433_1234, 0x4412_3456, 0x1234_5678];
    let right = [0x1234_5678, 0x3456_7811, 0x5678_2211, 0x7833_2211];
    for offset in 0..4 {
        let index = offset as usize;
        assert_eq!(store(0x2A, offset), left[index], "swl {offset}");
        assert_eq!(store(0x2E, offset), right[index], "swr {offset}");
    }
}

#[test]
fn a_linked_store_needs_a_linked_load() {
    let sc = immediate(0x38, 1, 2, 0);
    let mut alone = Machine::new(&[sc]).with(&[(1, 9), (2, DATA)]).run(1);
    assert_eq!((alone.cpu.register(1), alone.load(DATA)), (0, 0));

    let program = [immediate(0x30, 3, 2, 0), sc, sc];
    let mut pair = Machine::new(&program).with(&[(1, 9), (2, DATA)]).run(2);
    assert_eq!((pair.cpu.register(1), pair.load(DATA)), (1, 9));
    assert_eq!(pair.run(1).cpu.register(1), 0, "the link is used");
}

#[test]
fn an_unaligned_address_is_an_exception() {
    for (opcode, offset) in [(0x23, 2), (0x21, 1), (0x25, 3), (0x30, 1)] {
        let exception = Exception::AddressLoad(VirtAddr(DATA + offset));
        let cause = access(opcode, 0, offset as i16).stop();
        assert_eq!(cause, StopCause::Exception(exception));
    }
    for (opcode, offset) in [(0x2B, 2), (0x29, 1), (0x38, 1)] {
        let exception = Exception::AddressStore(VirtAddr(DATA + offset));
        let cause = access(opcode, 0, offset as i16).stop();
        assert_eq!(cause, StopCause::Exception(exception));
    }
}

#[test]
fn four_segments_show_the_same_memory() {
    for segment in [0, 0x4000_0000, 0x8000_0000, 0xA000_0000] {
        let program = [immediate(0x23, 1, 2, 0)];
        let address = segment | DATA & 0x1FFF_FFFF;
        let mut machine = Machine::new(&program).with(&[(2, address)]);
        machine.store(DATA, FIRST);
        assert_eq!(machine.run(1).cpu.register(1), FIRST, "{segment:#x}");
    }
}

#[test]
fn other_segments_stop_the_machine() {
    for address in [0x2800_0000, 0x6800_0000, 0xC800_0000, 0xE800_0000] {
        let program = [immediate(0x23, 1, 2, 0)];
        let mut machine = Machine::new(&program).with(&[(2, address)]);
        assert_eq!(machine.stop(), StopCause::Segment(VirtAddr(address)));
    }
}

#[test]
fn an_unmapped_address_stops_the_machine() {
    let program = [immediate(0x23, 1, 2, 0)];
    let mut machine = Machine::new(&program).with(&[(2, 0x9000_0000)]);
    let fault = Fault::Unmapped(PhysAddr(0x1000_0000));
    assert_eq!(machine.stop(), StopCause::Fault(fault));
}
