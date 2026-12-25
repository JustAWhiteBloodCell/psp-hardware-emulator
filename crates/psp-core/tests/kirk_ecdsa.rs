//! The ECDSA mode of command 1. All keys and data in this file are invented.

use psp_core::{
    address::PhysAddr,
    crypto::{aes::Aes128, sha1::sha1},
    device::Device,
    fault::Fault,
    kirk::{
        Kirk,
        keys::{Keys, KeysError},
    },
    memory::Memory,
};

const MASTER: &str = "kirk1 = 11111111111111111111111111111111";
const MASTER_KEY: [u8; 16] = [0x11; 16];
const DATA_KEY: [u8; 16] = [0x33; 16];
const PLAIN: &[u8; 40] = b"This is an invented program. 40 bytes!!!";

const PRIME: u128 = 0x3860_c4b8_ee35_4d43;
const A: u128 = 0x0a6f_5c8a_aa44_d5d1;
const ORDER: u128 = 0x0e18_312e_3b8d_5351;
const BASE: [u128; 2] = [0x08c0_65e1_c155_4dd7, 0x21b6_6d28_c715_4818];
const PUBLIC: [u128; 2] = [0x252a_a55a_b38d_753b, 0x13c7_e934_dc25_fec3];
const PRIVATE: u128 = 0x04d3_27a4_6092_2bdc;
/// Each signature uses the same random number, so `r` is fixed. A real signer must not do this.
const R: u128 = 0x06f3_c944_eb49_878f;
const INVERSE_OF_RANDOM: u128 = 0x0bfe_c8ea_0ec9_c3c6;

const SOURCE: PhysAddr = PhysAddr(0x0800_1000);
const TARGET: PhysAddr = PhysAddr(0x0800_8000);

fn key_line(public: [u128; 2]) -> String {
    let numbers = [PRIME, A, ORDER, BASE[0], BASE[1], public[0], public[1]];
    let value = numbers.map(|n| format!("{n:042x}")).concat();
    format!("kirk1-ecdsa = {value}")
}

fn sign(data: &[u8]) -> Vec<u8> {
    let hash = sha1(data);
    let hash = hash
        .iter()
        .fold(0, |rest, byte| (rest << 8 | u128::from(*byte)) % ORDER);
    let s = INVERSE_OF_RANDOM * ((hash + R * PRIVATE) % ORDER) % ORDER;
    [R, s]
        .map(|n| [&[0; 4][..], &n.to_be_bytes()].concat())
        .concat()
}

fn sign_block(block: &mut [u8]) {
    let header = sign(&block[0x60..0x90]);
    let all = sign(&block[0x60..]);
    block[0x10..0x38].copy_from_slice(&header);
    block[0x38..0x60].copy_from_slice(&all);
}

fn put(block: &mut [u8], offset: usize, value: u32) {
    block[offset..][..4].copy_from_slice(&value.to_le_bytes());
}

/// There are 0x20 bytes between the header and the data.
fn signed_block() -> Vec<u8> {
    let mut block = Aes128::new(&MASTER_KEY).encrypt(DATA_KEY).to_vec();
    block.resize(0x90, 0);
    put(&mut block, 0x60, 1);
    put(&mut block, 0x64, 1);
    put(&mut block, 0x70, PLAIN.len() as u32);
    put(&mut block, 0x74, 0x20);
    block.extend([0x55; 0x20]);
    let aes = Aes128::new(&DATA_KEY);
    let mut previous = [0; 16];
    for chunk in PLAIN.chunks(16) {
        for (byte, plain) in previous.iter_mut().zip(chunk) {
            *byte ^= plain;
        }
        previous = aes.encrypt(previous);
        block.extend(previous);
    }
    sign_block(&mut block);
    block
}

struct Bench {
    kirk: Kirk,
    memory: Memory,
}

impl Bench {
    fn new(keys: &str, input: &[u8]) -> Self {
        let mut memory = Memory::new([0; 0x1000]);
        let area = memory.slice_mut(SOURCE, input.len()).unwrap();
        area.copy_from_slice(input);
        let kirk = Kirk::new(Keys::parse(keys).unwrap(), [7; 32]);
        Self { kirk, memory }
    }

    fn with_key(input: &[u8]) -> Self {
        Self::new(&format!("{MASTER}\n{}\n", key_line(PUBLIC)), input)
    }

    /// Gives the result code.
    fn run(&mut self) -> Result<u32, Fault> {
        for (offset, value) in [(0x10, 1), (0x2C, SOURCE.0), (0x30, TARGET.0), (0x0C, 1)] {
            self.kirk.write(offset, value, &mut self.memory)?;
        }
        self.kirk.read(0x14)
    }

    fn bytes(&self, at: PhysAddr, size: usize) -> &[u8] {
        self.memory.slice(at, size).unwrap()
    }
}

#[test]
fn a_correct_signature_permits_the_decryption() {
    let mut bench = Bench::with_key(&signed_block());
    assert_eq!(bench.run(), Ok(0));
    assert_eq!(bench.bytes(TARGET, 40), PLAIN);
    assert_eq!(bench.bytes(PhysAddr(TARGET.0 + 40), 8), [0; 8]);
}

#[test]
fn one_changed_bit_in_a_signed_range_is_incorrect() {
    let cases = [
        // The signature of the header, and the header.
        (0x10, 3),
        (0x23, 3),
        (0x24, 3),
        (0x37, 3),
        (0x65, 3),
        (0x68, 3),
        (0x6C, 3),
        (0x70, 3),
        (0x74, 3),
        (0x78, 3),
        (0x8F, 3),
        // The signature of the data, the padding, the data and the end of the last block.
        (0x38, 4),
        (0x4B, 4),
        (0x4C, 4),
        (0x5F, 4),
        (0x90, 4),
        (0xAF, 4),
        (0xB0, 4),
        (0xD7, 4),
        (0xDF, 4),
    ];
    for (offset, expected) in cases {
        let mut block = signed_block();
        block[offset] ^= 1;
        let mut bench = Bench::with_key(&block);
        assert_eq!(bench.run(), Ok(expected), "byte {offset:#x}");
        assert_eq!(bench.bytes(TARGET, 40), [0; 40]);
        assert_eq!(bench.bytes(SOURCE, block.len()), block);
    }
}

#[test]
fn an_incorrect_data_signature_erases_the_input_if_the_header_permits_it() {
    let mut block = signed_block();
    put(&mut block, 0x68, 1);
    sign_block(&mut block);
    block[0xB1] ^= 1;
    let mut bench = Bench::with_key(&block);
    assert_eq!(bench.run(), Ok(4));
    assert_eq!(bench.bytes(SOURCE, block.len()), vec![0; block.len()]);
}

#[test]
fn a_missing_key_is_a_fault() {
    let mut bench = Bench::new(MASTER, &signed_block());
    let fault = Fault::Unsupported {
        device: "KIRK",
        what: "no key kirk1-ecdsa for the signature mode",
        value: 1,
    };
    assert_eq!(bench.run(), Err(fault));
    assert_eq!(bench.bytes(TARGET, 40), [0; 40]);
}

#[test]
fn an_incorrect_key_gives_the_line() {
    let good = key_line(PUBLIC);
    let not_on_the_curve = key_line([PUBLIC[0], PUBLIC[1] + 1]);
    let too_short = &good[..good.len() - 1];
    for line in [&not_on_the_curve, too_short, "kirk1-ecdsa = 00"] {
        let result = Keys::parse(&format!("{MASTER}\n{line}\n"));
        assert_eq!(result.err(), Some(KeysError::Line(2)));
    }
    let result = Keys::parse(&format!("{MASTER}\n{good}\n{good}\n"));
    assert_eq!(result.err(), Some(KeysError::Line(3)));
}

#[test]
fn an_incorrect_curve_for_command_17_gives_the_line() {
    let line = |curve: [u128; 5]| {
        let value = curve.map(|n| format!("{n:042x}")).concat();
        format!("kirk17-curve = {value}")
    };
    let good = [PRIME, A, ORDER, BASE[0], BASE[1]];
    assert!(Keys::parse(&format!("{MASTER}\n{}\n", line(good))).is_ok());
    for index in 0..5 {
        let mut curve = good;
        curve[index] += 2;
        let result = Keys::parse(&format!("{MASTER}\n{}\n", line(curve)));
        assert_eq!(result.err(), Some(KeysError::Line(2)), "number {index}");
    }
    let good = line(good);
    let result = Keys::parse(&format!("{MASTER}\n{good}\n{good}\n"));
    assert_eq!(result.err(), Some(KeysError::Line(3)));
}
