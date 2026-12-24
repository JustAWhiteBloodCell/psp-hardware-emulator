use psp_core::{
    address::PhysAddr,
    device::Device,
    dma_copy::{self, Channel, Interrupts},
    fault::Fault,
    memory::Memory,
};

const FROM: u32 = 0x0800_1000;
const TO: u32 = 0x0800_2000;
const LIST: u32 = 0x0800_3000;
const START: u32 = 0xC001;
/// The two addresses increase, and there is an interrupt at the end.
const LAST: u32 = 0x8C00_0000;
const MORE: u32 = 0x0C00_0000;
const LINE: u64 = 1 << 21;

struct Dma {
    channel: Channel,
    interrupts: Interrupts,
    memory: Memory,
}

impl Dma {
    fn new() -> Self {
        let (channel, interrupts) = dma_copy::new();
        let mut memory = Memory::new([0; 0x1000]);
        let source = memory.slice_mut(PhysAddr(FROM), 0x100).unwrap();
        for (index, byte) in source.iter_mut().enumerate() {
            *byte = index as u8;
        }
        Self {
            channel,
            interrupts,
            memory,
        }
    }

    fn start(&mut self, descriptor: [u32; 4], configuration: u32) -> Result<(), Fault> {
        for (offset, value) in (0..).step_by(4).zip(descriptor) {
            self.channel.write(offset, value, &mut self.memory)?;
        }
        self.channel.write(0x10, configuration, &mut self.memory)
    }

    fn descriptor(&mut self, at: u32, words: [u32; 4]) {
        for (address, word) in (at..).step_by(4).zip(words) {
            let data = word.to_le_bytes();
            self.memory.write(PhysAddr(address), data).unwrap();
        }
    }

    fn copied(&self, size: usize) -> &[u8] {
        self.memory.slice(PhysAddr(TO), size).unwrap()
    }
}

/// A control value with this unit for the source and the destination.
fn control(flags: u32, unit: u32, count: u32) -> u32 {
    flags | unit << 21 | unit << 18 | count
}

fn bytes(range: std::ops::Range<u8>) -> Vec<u8> {
    range.collect()
}

#[test]
fn it_copies_units_of_each_size() {
    for (unit, count) in [(0, 32), (1, 16), (2, 8), (3, 4), (4, 2)] {
        let mut dma = Dma::new();
        dma.start([FROM, TO, 0, control(LAST, unit, count)], START)
            .unwrap();
        assert_eq!(dma.copied(32), bytes(0..32), "unit {unit}");
        assert_eq!(dma.copied(33)[32], 0, "unit {unit}");
    }
}

#[test]
fn the_burst_size_has_no_effect() {
    let mut dma = Dma::new();
    let burst = 1 << 15 | 1 << 12;
    dma.start([FROM, TO, 0, control(LAST, 4, 2) | burst], START)
        .unwrap();
    assert_eq!(dma.copied(32), bytes(0..32));
}

/// See docs/hardware/dma.md#addresses
#[test]
fn bit_30_marks_an_address_of_a_user_program() {
    let mut dma = Dma::new();
    let user = 1 << 30;
    dma.start([FROM | user, TO | user, 0, control(LAST, 4, 2)], START)
        .unwrap();
    assert_eq!(dma.copied(32), bytes(0..32));
    assert_eq!(dma.channel.read(0x00), Ok((FROM + 32) | user));
}

#[test]
fn it_follows_the_list_of_descriptors() {
    let mut dma = Dma::new();
    let end = control(LAST, 2, 2);
    dma.descriptor(
        LIST,
        [FROM + 0x40, TO + 8, LIST + 0x10, control(MORE, 2, 1)],
    );
    dma.descriptor(LIST + 0x10, [FROM + 0x80, TO + 12, 0, end]);
    dma.start([FROM, TO, LIST, control(MORE, 2, 2)], START)
        .unwrap();
    let expected = [bytes(0..8), bytes(0x40..0x44), bytes(0x80..0x88)].concat();
    assert_eq!(dma.copied(20), expected);
    assert_eq!(dma.channel.interrupts(), LINE);
}

#[test]
fn a_program_clears_the_interrupt_at_the_end() {
    let mut dma = Dma::new();
    assert_eq!(dma.channel.interrupts(), 0);
    dma.start([FROM, TO, 0, control(LAST, 2, 1)], START)
        .unwrap();
    assert_eq!(dma.channel.interrupts(), LINE);
    for (offset, value) in [(0x04, 0x10), (0x0C, 0), (0x14, 0x10), (0x18, 0)] {
        assert_eq!(dma.interrupts.read(offset), Ok(value), "{offset:#x}");
    }
    dma.interrupts.write(0x08, 0, &mut dma.memory).unwrap();
    assert_eq!(dma.channel.interrupts(), LINE);
    dma.interrupts.write(0x08, 0x10, &mut dma.memory).unwrap();
    assert_eq!(dma.channel.interrupts(), 0);
    assert_eq!(dma.interrupts.read(0x04), Ok(0));
}

#[test]
fn a_descriptor_without_bit_31_gives_no_interrupt() {
    let mut dma = Dma::new();
    dma.start([FROM, TO, 0, control(MORE, 2, 1)], START)
        .unwrap();
    assert_eq!(dma.copied(4), bytes(0..4));
    assert_eq!(dma.channel.interrupts(), 0);
}

#[test]
fn the_registers_show_the_end_of_the_copy() {
    let mut dma = Dma::new();
    dma.start([FROM, TO, 0, control(LAST, 2, 2)], START)
        .unwrap();
    let registers = [FROM + 8, TO + 8, 0, control(LAST, 2, 0), START - 1];
    for (offset, value) in (0..).step_by(4).zip(registers) {
        assert_eq!(dma.channel.read(offset), Ok(value), "{offset:#x}");
    }
}

#[test]
fn a_program_can_stop_the_channel() {
    let mut dma = Dma::new();
    dma.start([FROM, TO, 0, control(LAST, 2, 2)], 0).unwrap();
    assert_eq!(dma.copied(8), [0; 8]);
    assert_eq!(dma.channel.read(0x10), Ok(0));
}

#[test]
fn a_control_value_that_we_do_not_know_is_a_fault() {
    let known = control(LAST, 2, 1);
    for value in [
        known | 1 << 24,
        known | 1 << 25,
        known | 1 << 28,
        known & !(1 << 26),
        known & !(1 << 27),
        known | 1 << 18,
        control(LAST, 5, 1),
    ] {
        let mut dma = Dma::new();
        let fault = Fault::Unsupported {
            device: "DMA copy",
            what: "the control value",
            value,
        };
        assert_eq!(dma.start([FROM, TO, 0, value], START), Err(fault));
        assert_eq!(dma.copied(4), [0; 4]);
    }
}

#[test]
fn a_different_configuration_is_a_fault() {
    for value in [1, 0xC801, 0x1_C001] {
        let mut dma = Dma::new();
        let fault = Fault::Unsupported {
            device: "DMA copy",
            what: "the configuration",
            value,
        };
        let descriptor = [FROM, TO, 0, control(LAST, 2, 1)];
        assert_eq!(dma.start(descriptor, value), Err(fault));
    }
}

#[test]
fn an_address_that_is_not_aligned_is_a_fault() {
    let word = control(LAST, 2, 1);
    for (descriptor, at) in [
        ([FROM + 2, TO, 0, word], FROM + 2),
        ([FROM, TO + 1, 0, word], TO + 1),
        ([FROM, TO, LIST + 1, word], LIST + 1),
    ] {
        let fault = Fault::Unaligned(PhysAddr(at));
        assert_eq!(Dma::new().start(descriptor, START), Err(fault));
    }
}

#[test]
fn a_list_with_no_end_is_a_fault() {
    let mut dma = Dma::new();
    let descriptor = [FROM, TO, LIST, control(MORE, 2, 1)];
    dma.descriptor(LIST, descriptor);
    let fault = Fault::Unsupported {
        device: "DMA copy",
        what: "a list with no end at",
        value: LIST,
    };
    assert_eq!(dma.start(descriptor, START), Err(fault));
}

#[test]
fn an_address_without_memory_is_a_fault() {
    let descriptor = [0x1000_0000, TO, 0, control(LAST, 2, 1)];
    let fault = Fault::Unmapped(PhysAddr(0x1000_0000));
    assert_eq!(Dma::new().start(descriptor, START), Err(fault));
}

#[test]
fn unknown_registers_and_interrupt_bits_are_faults() {
    let mut dma = Dma::new();
    let fault = |offset| Fault::Register {
        device: "DMA copy",
        offset,
    };
    assert_eq!(dma.channel.read(0x14), Err(fault(0x14)));
    assert_eq!(dma.interrupts.read(0x00), Err(fault(0x00)));
    let write = dma.interrupts.write(0x04, 0x10, &mut dma.memory);
    assert_eq!(write, Err(fault(0x04)));
    let write = dma.interrupts.write(0x08, 0x20, &mut dma.memory);
    let bit = Fault::Unsupported {
        device: "DMA copy",
        what: "the interrupt bits",
        value: 0x20,
    };
    assert_eq!(write, Err(bit));
}
