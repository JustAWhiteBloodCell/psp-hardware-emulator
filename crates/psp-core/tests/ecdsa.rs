//! The curves and the keys are invented. The function `ecdsa_is_correct` of
//! `tools/psp_crypto.py` gave each result of the tables.

use psp_core::crypto::{ecdsa::PublicKey, sha1::sha1};

/// The prime, `a`, the order, the base point and the public point.
const CURVE_32: [&str; 7] = [
    "8559e45b", "652af421", "21567917", "8269049c", "2da44da2", "348850bf", "604551a4",
];

/// `r` and `s` for the text "case 0" and the next numbers.
const CASES_32: [(&str, &str, bool); 6] = [
    ("1cc0fa0e", "15ec518c", true),
    ("37fcaaa", "1a02572d", false),
    ("1625ca8a", "1ef47f9d", true),
    ("3bd0af3", "16e74c53", false),
    ("c5b25f1", "186f51e9", true),
    ("b08d45d", "1dd271fc", false),
];

const CURVE_62: [&str; 7] = [
    "3860c4b8ee354d43",
    "a6f5c8aaa44d5d1",
    "e18312e3b8d5351",
    "8c065e1c1554dd7",
    "21b66d28c7154818",
    "252aa55ab38d753b",
    "13c7e934dc25fec3",
];

/// `r` and `s` for the text "case 0" and the next numbers.
const CASES_62: [(&str, &str, bool); 6] = [
    ("9f9d80eb9ed6772", "bc4a94c2f0f5c4c", true),
    ("6aaeaf4b85a3f4f", "4546aae205681b", false),
    ("8396b26626fa9c9", "67c647996adae60", true),
    ("a480cf9c58357af", "435f7103151a609", false),
    ("4423ec66aaab66", "31e31a126f8ac85", true),
    ("9b08c70379f9cb0", "bdb87b7a1703706", false),
];

const CURVE_160: [&str; 7] = [
    "a88079d565523eceb9cfdf248cb27517bdbf09e3",
    "2fbf90f7cdb1dfb7ed3cb12a01fe2460752462e4",
    "2a201e7559548fb3ae73f7c9232c9d45ef6fc279",
    "49b75e19ff45b47ea334249f5c0ebb283217f3ff",
    "97fbd748b60f34a648fe3d599e8b8113db6cbf35",
    "2482e7b0dc1bf52995338f10d50818bc4f56cb2d",
    "135b956b485eecfc0d4c03af3add261af4075644",
];

/// `r` and `s` for the text "case 0" and the next numbers.
const CASES_160: [(&str, &str, bool); 6] = [
    (
        "488445d7495beeee307c8ce7aa7230baccfe12e",
        "d1046295a5a2fe3dae2ad9d4e2b9d22f72aee6e",
        true,
    ),
    (
        "d5a68b0fc713ed1fe0eef4dab9a659985a3a402",
        "2143d23b38cad460e81670a1e242317b7276785f",
        false,
    ),
    (
        "322bc981215d461de1e15cce5a22836ae7b904c",
        "29aebed7e17ac061fbe2c5e624c6a282c3475df1",
        true,
    ),
    (
        "231263d292a816084025381e7508fae318a59510",
        "2887a5e446e7c88c2e8aaedb7cc4bda0d2cd4432",
        false,
    ),
    (
        "7a165968f23d2dea53de529d5217a962d3e67a9",
        "ca4b08dd0d4d06f0020c8687abd7fe879a1d4ff",
        true,
    ),
    (
        "214ab1e558483bcb43ab17672e33f96f16129f58",
        "41e4d44d89cc05d64888a6fa79e12e6f073ea06",
        false,
    ),
];

/// With this `r`, the sum of the two points for the text "infinity" is the point at infinity.
const INFINITY: [([&str; 7], &str); 3] = [
    (CURVE_32, "d3d6a42"),
    (CURVE_62, "afd728f6843d5da"),
    (CURVE_160, "2971ffc35e080acac2ee8236eda65a86c4f396c"),
];

fn number<const N: usize>(text: &str) -> [u8; N] {
    let text = format!("{text:0>width$}", width = 2 * N);
    std::array::from_fn(|i| u8::from_str_radix(&text[2 * i..][..2], 16).unwrap())
}

fn key(curve: [&str; 7]) -> Option<PublicKey> {
    let bytes = curve.map(number::<21>).concat();
    PublicKey::parse(bytes.as_slice().try_into().unwrap())
}

fn accepts(curve: [&str; 7], text: &str, r: &str, s: &str) -> bool {
    let signature = [number::<20>(r), number(s)].concat();
    key(curve).unwrap().accepts(
        &sha1(text.as_bytes()),
        signature.as_slice().try_into().unwrap(),
    )
}

/// Adds the order, so the value stays the same for the arithmetic.
fn add_order(value: &str) -> String {
    let number = |text| u128::from_str_radix(text, 16).unwrap();
    format!("{:x}", number(value) + number(CURVE_62[2]))
}

#[test]
fn signatures_agree_with_the_python_tool() {
    for (curve, cases) in [
        (CURVE_32, CASES_32),
        (CURVE_62, CASES_62),
        (CURVE_160, CASES_160),
    ] {
        for (index, (r, s, expected)) in cases.into_iter().enumerate() {
            let text = format!("case {index}");
            assert_eq!(accepts(curve, &text, r, s), expected, "{text}, {r}");
        }
    }
}

#[test]
fn a_number_that_is_zero_or_not_less_than_the_order_is_incorrect() {
    let (r, s, _) = CASES_62[0];
    assert!(accepts(CURVE_62, "case 0", r, s));
    let most = "f".repeat(40);
    for bad in ["0", CURVE_62[2], &most] {
        assert!(!accepts(CURVE_62, "case 0", bad, s), "r = {bad}");
        assert!(!accepts(CURVE_62, "case 0", r, bad), "s = {bad}");
    }
    assert!(!accepts(CURVE_62, "case 0", &add_order(r), s));
    assert!(!accepts(CURVE_62, "case 0", r, &add_order(s)));
}

#[test]
fn the_point_at_infinity_is_incorrect() {
    for (curve, r) in INFINITY {
        assert!(!accepts(curve, "infinity", r, "5"), "{r}");
    }
}

#[test]
fn a_key_with_an_incorrect_number_is_not_accepted() {
    assert!(key(CURVE_62).is_some());
    for index in 0..7 {
        let last = CURVE_62[index].len() - 1;
        for digit in ["0", "7", "e"] {
            let text = format!("{}{digit}", &CURVE_62[index][..last]);
            let mut curve = CURVE_62;
            curve[index] = &text;
            assert_eq!(
                key(curve).is_some(),
                text == CURVE_62[index],
                "{index}, {digit}"
            );
        }
    }
    assert!(key(["0"; 7]).is_none());
    assert!(key(["1"; 7]).is_none());
    assert!(key([&"f".repeat(42); 7]).is_none());
}
