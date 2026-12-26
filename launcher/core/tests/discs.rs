mod common;
#[path = "common/disc.rs"]
mod disc;

use common::Folder;
use disc::{iso, param_sfo};
use launcher_core::discs::{Disc, Error, Version};

fn open(bytes: &[u8]) -> Result<Disc, Error> {
    let folder = Folder::new();
    Disc::open(&folder.write("disc.iso", bytes))
}

fn game(version: &str) -> Vec<u8> {
    param_sfo(&[
        ("DISC_ID", "TEST00001"),
        ("PSP_SYSTEM_VER", version),
        ("TITLE", "Our Test"),
    ])
}

#[test]
fn a_disc_tells_its_title_and_the_necessary_firmware() {
    let disc = open(&iso(&game("2.50"))).unwrap();
    assert_eq!(disc.title, "Our Test");
    assert_eq!(disc.id, "TEST00001");
    assert_eq!(disc.firmware, "2.50".parse().ok());
}

#[test]
fn a_firmware_is_new_enough_or_too_old() {
    let version = |text: &str| text.parse::<Version>().unwrap();
    let disc = open(&iso(&game("2.50"))).unwrap();
    assert!(disc.starts_with(version("2.50")));
    assert!(disc.starts_with(version("6.61")));
    assert!(!disc.starts_with(version("1.50")));
    assert_eq!(version("6.61").to_string(), "6.61");
    assert_eq!(version("1.00").to_string(), "1.00");
}

#[test]
fn a_text_that_is_no_version_is_an_error() {
    for text in [
        "", "2", "2.", ".5", "2.5x", "2.505", "-1.50", "+1.50", "1000.00",
    ] {
        assert!(text.parse::<Version>().is_err(), "{text:?}");
    }
}

/// The app can then show the disc without a warning.
#[test]
fn a_disc_without_a_version_starts_with_each_firmware() {
    let disc = open(&iso(&param_sfo(&[("TITLE", "Our Test")]))).unwrap();
    assert_eq!(disc.firmware, None);
    assert!(disc.starts_with("1.00".parse().unwrap()));
}

#[test]
fn a_disc_without_a_title_is_an_error() {
    let result = open(&iso(&param_sfo(&[("DISC_ID", "TEST00001")])));
    assert!(matches!(result, Err(Error::NoGame)));
}

#[test]
fn a_file_that_is_no_disc_is_an_error() {
    assert!(matches!(open(b""), Err(Error::NoDisc)));
    assert!(matches!(open(&vec![0; 2048 * 20]), Err(Error::NoDisc)));
    assert!(matches!(
        open(b"CISO and then compressed data"),
        Err(Error::Compressed)
    ));
}

/// A damaged file must not stop the app or use all memory.
#[test]
fn a_damaged_disc_is_an_error_and_not_a_panic() {
    let good = iso(&game("2.50"));
    for at in (16 * 2048..good.len()).filter(|&at| good[at] != 0) {
        for value in [0, 1, 0x7F, 0xFF] {
            let mut bad = good.clone();
            bad[at] = value;
            let _result = open(&bad);
        }
    }
    for length in [2048 * 16, 2048 * 17, 2048 * 18 + 40, 2048 * 20 + 10] {
        assert!(open(&good[..length]).is_err(), "{length}");
    }
}

#[test]
fn a_folder_shows_its_discs_and_the_files_that_it_cannot_read() {
    let folder = Folder::new();
    folder.write("b.iso", &iso(&game("1.50")));
    folder.write("A.ISO", b"damaged");
    folder.write("text.txt", b"");
    let found = launcher_core::discs::scan(folder.path()).unwrap();
    let names: Vec<_> = found
        .iter()
        .map(|(path, _)| path.file_name().unwrap())
        .collect();
    assert_eq!(names, ["A.ISO", "b.iso"]);
    assert!(found[0].1.is_err() && found[1].1.is_ok());
}
