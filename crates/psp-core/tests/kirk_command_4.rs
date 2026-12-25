//! All keys and data in this file are invented. See docs/hardware/kirk.md#data-layout-of-command-4

use psp_core::{
    address::PhysAddr,
    device::Device,
    fault::Fault,
    kirk::{Kirk, keys::Keys},
    memory::Memory,
};

const KEYS: &str = "kirk1 = 11111111111111111111111111111111\n\
    kirk7-21 = 22222222222222222222222222222222\n";
const SOURCE: PhysAddr = PhysAddr(0x0800_1000);
const TARGET: PhysAddr = PhysAddr(0x0800_8000);
const LAST: PhysAddr = PhysAddr(0x0800_C000);
const PLAIN: &[u8; 48] = b"This is an invented text. It has 48 bytes. 12345";
const HEADER: usize = 0x14;

const START: u32 = 0x0C;
const COMMAND: u32 = 0x10;
const RESULT: u32 = 0x14;
const SOURCE_ADDRESS: u32 = 0x2C;
const TARGET_ADDRESS: u32 = 0x30;

struct Bench {
    kirk: Kirk,
    memory: Memory,
}

impl Bench {
    fn without_seed() -> Self {
        Self {
            kirk: Kirk::new(Keys::parse(KEYS).unwrap(), [7; 32]),
            memory: Memory::new([0; 0x1000]),
        }
    }

    fn new() -> Self {
        let mut bench = Self::without_seed();
        assert_eq!(bench.run(15, SOURCE, TARGET), Ok(0));
        bench
    }

    fn run(&mut self, command: u32, source: PhysAddr, target: PhysAddr) -> Result<u32, Fault> {
        for (register, value) in [
            (COMMAND, command),
            (SOURCE_ADDRESS, source.0),
            (TARGET_ADDRESS, target.0),
            (START, 1),
        ] {
            self.kirk.write(register, value, &mut self.memory)?;
        }
        self.kirk.read(RESULT)
    }

    fn encrypt(&mut self, input: &[u8], target: PhysAddr) -> Result<u32, Fault> {
        let area = self.memory.slice_mut(SOURCE, input.len()).unwrap();
        area.copy_from_slice(input);
        self.run(4, SOURCE, target)
    }

    fn bytes(&self, at: PhysAddr, size: usize) -> &[u8] {
        self.memory.slice(at, size).unwrap()
    }
}

fn put(data: &mut [u8], offset: usize, value: u32) {
    data[offset..][..4].copy_from_slice(&value.to_le_bytes());
}

/// The bytes that KIRK does not use have the value `0x5A`.
fn input(data: &[u8]) -> Vec<u8> {
    let mut block = vec![0x5A; HEADER];
    put(&mut block, 0x00, 4);
    put(&mut block, 0x0C, 0x5A5A_0021);
    put(&mut block, 0x10, data.len() as u32);
    block.extend(data);
    block
}

#[test]
fn command_7_decrypts_the_output_of_command_4() {
    for size in [0x10, 0x30] {
        for target in [TARGET, SOURCE] {
            let mut bench = Bench::new();
            assert_eq!(bench.encrypt(&input(&PLAIN[..size]), target), Ok(0));
            let data = PhysAddr(target.0 + HEADER as u32);
            assert_ne!(bench.bytes(data, size), &PLAIN[..size]);
            assert_eq!(bench.run(7, target, LAST), Ok(0));
            assert_eq!(bench.bytes(LAST, size), &PLAIN[..size]);
        }
    }
}

#[test]
fn only_the_mode_of_the_header_changes() {
    let mut bench = Bench::new();
    let mut expected = input(PLAIN);
    assert_eq!(bench.encrypt(&expected, TARGET), Ok(0));
    put(&mut expected, 0x00, 5);
    assert_eq!(bench.bytes(TARGET, HEADER), &expected[..HEADER]);
    let end = PhysAddr(TARGET.0 + expected.len() as u32);
    assert_eq!(bench.bytes(end, 16), [0; 16]);
}

/// The first incorrect value of the sequence gives the result.
#[test]
fn incorrect_input_gives_a_result_and_no_output() {
    let mut block = input(PLAIN);
    let mut bench = Bench::new();
    // The offset, the value and the result.
    for (offset, value, expected) in [
        (0x0C, 0x40, 0x0E),
        (0x10, 0, 0x10),
        (0x0C, 0x121, 0x02),
        (0x0C, 0x21, 0x10),
        (0x00, 5, 0x02),
    ] {
        put(&mut block, offset, value);
        assert_eq!(bench.encrypt(&block, TARGET), Ok(expected), "{value:#x}");
        assert_eq!(bench.bytes(TARGET, 4), [0, 0, 0, 0]);
    }
}

#[test]
fn a_seed_is_necessary_after_a_correct_mode() {
    let mut block = input(&[]);
    assert_eq!(Bench::without_seed().encrypt(&block, TARGET), Ok(0x0C));
    put(&mut block, 0x00, 5);
    assert_eq!(Bench::without_seed().encrypt(&block, TARGET), Ok(0x02));
}

#[test]
fn an_absent_key_and_an_incomplete_block_are_faults() {
    let unsupported = |what, value| {
        Err(Fault::Unsupported {
            device: "KIRK",
            what,
            value,
        })
    };
    let mut absent = input(PLAIN);
    put(&mut absent, 0x0C, 0x22);
    let result = Bench::new().encrypt(&absent, TARGET);
    assert_eq!(result, unsupported("missing key", 0x22));
    let result = Bench::new().encrypt(&input(&PLAIN[..40]), TARGET);
    assert_eq!(result, unsupported("size for command 4", 40));
}
