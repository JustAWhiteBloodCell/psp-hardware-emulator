//! Command 17 examines a signature. The curve, the key pair and the data are invented.
//! See docs/hardware/kirk.md#data-layout-of-command-17

use psp_core::{
    address::PhysAddr,
    crypto::sha1::sha1,
    device::Device,
    fault::Fault,
    kirk::{Kirk, keys::Keys},
    memory::Memory,
};

const MASTER: &str = "kirk1 = 11111111111111111111111111111111";
/// The prime, `a`, the order and the base point.
const CURVE: [u128; 5] = [
    0x3860_c4b8_ee35_4d43,
    0x0a6f_5c8a_aa44_d5d1,
    0x0e18_312e_3b8d_5351,
    0x08c0_65e1_c155_4dd7,
    0x21b6_6d28_c715_4818,
];
const PUBLIC: [u128; 2] = [0x252a_a55a_b38d_753b, 0x13c7_e934_dc25_fec3];
/// The signature of the text "case 0". The file ecdsa.rs has the same one.
const SIGNATURE: [u128; 2] = [0x09f9_d80e_b9ed_6772, 0x0bc4_a94c_2f0f_5c4c];

const SOURCE: PhysAddr = PhysAddr(0x0800_1000);

fn key_line(curve: [u128; 5]) -> String {
    let value = curve.map(|n| format!("{n:042x}")).concat();
    format!("kirk17-curve = {value}")
}

fn half(number: u128) -> Vec<u8> {
    [&[0; 4][..], &number.to_be_bytes()].concat()
}

fn input() -> Vec<u8> {
    let hash = sha1(b"case 0").to_vec();
    [
        half(PUBLIC[0]),
        half(PUBLIC[1]),
        hash,
        half(SIGNATURE[0]),
        half(SIGNATURE[1]),
    ]
    .concat()
}

/// Gives the result code. The input must stay the same.
fn run(keys: &str, input: &[u8]) -> Result<u32, Fault> {
    let mut memory = Memory::new([0; 0x1000]);
    let area = memory.slice_mut(SOURCE, input.len()).unwrap();
    area.copy_from_slice(input);
    let mut kirk = Kirk::new(Keys::parse(keys).unwrap(), [7; 32]);
    for (offset, value) in [(0x10, 17), (0x2C, SOURCE.0), (0x30, SOURCE.0), (0x0C, 1)] {
        kirk.write(offset, value, &mut memory)?;
    }
    assert_eq!(memory.slice(SOURCE, input.len()).unwrap(), input);
    kirk.read(0x14)
}

fn run_with_curve(input: &[u8]) -> Result<u32, Fault> {
    run(&format!("{MASTER}\n{}\n", key_line(CURVE)), input)
}

#[test]
fn a_correct_signature_gives_0_and_no_output() {
    assert_eq!(input().len(), 0x64);
    assert_eq!(run_with_curve(&input()), Ok(0));
}

#[test]
fn one_changed_bit_gives_5() {
    for offset in 0..0x64 {
        let mut input = input();
        input[offset] ^= 1;
        assert_eq!(run_with_curve(&input), Ok(5), "byte {offset:#x}");
    }
    assert_eq!(run_with_curve(&[0; 0x64]), Ok(5));
    assert_eq!(run_with_curve(&[0xFF; 0x64]), Ok(5));
}

#[test]
fn a_different_signer_gives_5() {
    let mut input = input();
    let base = [half(CURVE[3]), half(CURVE[4])].concat();
    input[..0x28].copy_from_slice(&base);
    assert_eq!(run_with_curve(&input), Ok(5));
}

#[test]
fn a_missing_curve_is_a_fault() {
    let fault = Fault::Unsupported {
        device: "KIRK",
        what: "no key kirk17-curve for the command",
        value: 17,
    };
    assert_eq!(run(MASTER, &input()), Err(fault));
}
