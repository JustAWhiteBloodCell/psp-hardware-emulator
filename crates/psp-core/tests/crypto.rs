//! Public test vectors only.

use psp_core::crypto::{aes::Aes128, cmac::cmac, sha1::sha1};

fn hex<const N: usize>(text: &str) -> [u8; N] {
    assert_eq!(text.len(), 2 * N);
    std::array::from_fn(|i| u8::from_str_radix(&text[2 * i..][..2], 16).unwrap())
}

#[test]
fn aes_agrees_with_fips_197_appendix_c1() {
    let aes = Aes128::new(&hex("000102030405060708090a0b0c0d0e0f"));
    let plain = hex("00112233445566778899aabbccddeeff");
    let cipher = hex("69c4e0d86a7b0430d8cdb78070b4c55a");
    assert_eq!(aes.encrypt(plain), cipher);
    assert_eq!(aes.decrypt(cipher), plain);
}

#[test]
fn aes_agrees_with_fips_197_appendix_b() {
    let aes = Aes128::new(&hex("2b7e151628aed2a6abf7158809cf4f3c"));
    let plain = hex("3243f6a8885a308d313198a2e0370734");
    let cipher = hex("3925841d02dc09fbdc118597196a0b32");
    assert_eq!(aes.encrypt(plain), cipher);
    assert_eq!(aes.decrypt(cipher), plain);
}

#[test]
fn cmac_agrees_with_rfc_4493() {
    let key = hex("2b7e151628aed2a6abf7158809cf4f3c");
    let message: [u8; 64] = hex(concat!(
        "6bc1bee22e409f96e93d7e117393172aae2d8a571e03ac9c9eb76fac45af8e51",
        "30c81c46a35ce411e5fbc1191a0a52eff69f2445df4f9b17ad2b417be66c3710",
    ));
    let results = [
        (0, "bb1d6929e95937287fa37d129b756746"),
        (16, "070a16b46b4d4144f79bdd9dd04a287c"),
        (40, "dfa66747de9ae63030ca32611497c827"),
        (64, "51f0bebf7e3b9d92fc49741779363cfe"),
    ];
    for (size, expected) in results {
        assert_eq!(cmac(&key, &message[..size]), hex(expected), "{size} bytes");
    }
}

#[test]
fn sha1_agrees_with_fips_180() {
    let long = vec![b'a'; 1_000_000];
    let results: [(&[u8], &str); 4] = [
        (b"", "da39a3ee5e6b4b0d3255bfef95601890afd80709"),
        (b"abc", "a9993e364706816aba3e25717850c26c9cd0d89d"),
        (
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1",
        ),
        (&long, "34aa973cd4c4daa4f61eeb2bdbad27316534016f"),
    ];
    for (data, expected) in results {
        assert_eq!(sha1(data), hex(expected), "{} bytes", data.len());
    }
}
