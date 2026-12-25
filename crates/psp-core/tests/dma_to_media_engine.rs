use psp_core::{
    address::PhysAddr,
    device::Device,
    dma_copy::{self, Interrupts},
    dma_to_media_engine::{Channel, Piece},
    fault::Fault,
    memory::Memory,
};

const DEVICE: &str = "DMA channel 2";
/// It is not aligned to the unit of 16 bytes.
const FROM: u32 = 0x0800_1002;
const TO: u32 = 0x0004_A000;
const LIST: u32 = 0x0800_3000;
const USER: u32 = 1 << 30;
const START: u32 = 0xC001;
const MORE: u32 = 0x0A90_9000;
const LAST: u32 = 0x8A90_9000;
const LINE: u64 = 1 << 21;

struct Dma {
    channel: Channel,
    interrupts: Interrupts,
    memory: Memory,
}

impl Dma {
    fn new() -> Self {
        let (_, mut interrupts) = dma_copy::new();
        let channel = Channel::new(&mut interrupts);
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
}

fn piece(at: u32, bytes: std::ops::Range<u8>) -> Piece {
    Piece {
        at: PhysAddr(at),
        data: bytes.collect(),
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}

#[test]
fn the_count_is_in_bytes() {
    let mut dma = Dma::new();
    dma.start([FROM | USER, TO | USER, 0, LAST | 5], START)
        .unwrap();
    assert_eq!(dma.channel.take_pieces(), [piece(TO, 0..5)]);
    assert_eq!(dma.channel.take_pieces(), []);
}

#[test]
fn it_follows_the_list_of_descriptors() {
    let mut dma = Dma::new();
    dma.descriptor(LIST, [FROM + 0x40, TO + 5, 0, LAST | 3]);
    dma.start([FROM, TO, LIST, MORE | 5], START).unwrap();
    let expected = [piece(TO, 0..5), piece(TO + 5, 0x40..0x43)];
    assert_eq!(dma.channel.take_pieces(), expected);
}

#[test]
fn only_bit_31_gives_an_interrupt_and_a_program_clears_it() {
    let mut dma = Dma::new();
    dma.start([FROM, TO, 0, MORE | 1], START).unwrap();
    assert_eq!(dma.channel.interrupts(), 0);
    dma.start([FROM, TO, 0, LAST | 1], START).unwrap();
    assert_eq!(dma.channel.interrupts(), LINE);
    assert_eq!(dma.interrupts.read(0x04), Ok(1 << 2));
    dma.interrupts.write(0x08, 1 << 4, &mut dma.memory).unwrap();
    assert_eq!(dma.channel.interrupts(), LINE, "a different channel");
    dma.interrupts.write(0x08, 1 << 2, &mut dma.memory).unwrap();
    assert_eq!(dma.channel.interrupts(), 0);
    assert_eq!(dma.interrupts.read(0x04), Ok(0));
}

#[test]
fn the_registers_show_the_end_of_the_copy() {
    let mut dma = Dma::new();
    dma.start([FROM, TO, 0, LAST | 5], START).unwrap();
    let registers = [FROM + 5, TO + 5, 0, LAST, START - 1];
    for (offset, value) in (0..).step_by(4).zip(registers) {
        assert_eq!(dma.channel.read(offset), Ok(value), "{offset:#x}");
    }
}

#[test]
fn a_program_can_stop_the_channel() {
    let mut dma = Dma::new();
    dma.start([FROM, TO, 0, LAST | 5], 0).unwrap();
    assert_eq!(dma.channel.take_pieces(), []);
    assert_eq!(dma.channel.read(0x10), Ok(0));
}

#[test]
fn a_form_that_we_do_not_know_is_a_fault() {
    for control in [LAST, LAST & !(1 << 27) | 1, LAST | 1 << 26 | 1, 0x8290_9001] {
        let result = Dma::new().start([FROM, TO, 0, control], START);
        assert_eq!(result, Err(unsupported("the control value", control)));
    }
    let result = Dma::new().start([FROM, TO, 0, LAST | 1], 1);
    assert_eq!(result, Err(unsupported("the configuration", 1)));
    let unknown = Fault::Register {
        device: DEVICE,
        offset: 0x14,
    };
    assert_eq!(Dma::new().channel.read(0x14), Err(unknown));
}

#[test]
fn a_list_with_no_end_is_a_fault() {
    let mut dma = Dma::new();
    let descriptor = [FROM, TO, LIST, MORE | 1];
    dma.descriptor(LIST, descriptor);
    let fault = unsupported("a list with no end at", LIST);
    assert_eq!(dma.start(descriptor, START), Err(fault));
}
