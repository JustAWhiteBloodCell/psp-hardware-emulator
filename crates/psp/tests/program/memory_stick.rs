use super::{
    saved_states::{near, refuse, run},
    with_files,
};
use psp::{stick_changes::StickChanges, stick_image::StickImage};
use psp_core::memory_stick::Storage;
use std::fs;

/// Sends bit 8 of 0x1C100080, which shows that there is a stick, as one byte.
const SEND_PRESENCE: [u32; 12] = [
    0x3C08_BC10, // lui t0, 0xBC10
    0x8D0A_0080, // lw t2, 0x80(t0)
    0,
    0x000A_5202, // srl t2, t2, 8
    0x314A_0001, // andi t2, t2, 1
    0x3C08_BE4C, // lui t0, 0xBE4C
    0x3409_0301, // ori t1, zero, 0x301
    0xAD09_0030, // sw t1, 0x30(t0)
    0x254A_0041, // addiu t2, t2, 'A'
    0xAD0A_0000, // sw t2, 0(t0)
    0x1000_FFFF, // wait
    0,
];

/// An invented image, and a path for its changes.
fn make_image(files: [&str; 3]) -> (String, String) {
    let image = near(files, "stick.img");
    fs::write(&image, vec![1; 32 * 512]).unwrap();
    (image, near(files, "stick.changes"))
}

/// Makes a file with a change to sector 5.
fn make_changes(image: &str, file: &str) {
    let mut storage = StickImage::open(image).unwrap();
    let changes = StickChanges::open(file, storage.clone()).unwrap();
    storage.write_sector(5, &[7; 512]).unwrap();
    changes.save().unwrap();
}

#[test]
fn boot_inserts_a_memory_stick() {
    with_files("stick", &SEND_PRESENCE, |files| {
        let (image, _) = make_image(files);
        let with_stick = run(files, "20", &["--memory-stick", &image]);
        assert!(with_stick.starts_with("B\n"), "{with_stick}");
        let without_stick = run(files, "20", &[]);
        assert!(without_stick.starts_with("A\n"), "{without_stick}");
    });
}

#[test]
fn boot_keeps_the_changes_to_the_stick_for_the_next_run() {
    with_files("stick-changes", &SEND_PRESENCE, |files| {
        let (image, changes) = make_image(files);
        let options = ["--memory-stick", &image, "--memory-stick-changes", &changes];
        run(files, "20", &options);
        let empty = fs::read(&changes).unwrap();
        assert_eq!(&empty[..8], b"PSPMSCHG");
        make_changes(&image, &changes);
        let changed = fs::read(&changes).unwrap();
        assert_ne!(changed, empty);
        run(files, "20", &options);
        assert_eq!(fs::read(&changes).unwrap(), changed);
        assert_eq!(fs::read(&image).unwrap(), vec![1; 32 * 512]);
    });
}

#[test]
fn the_options_of_the_stick_must_be_correct() {
    with_files("stick-options", &SEND_PRESENCE, |files| {
        let error = refuse(files, "1", &["--memory-stick", "/no/such/stick"]);
        assert!(error.contains("/no/such/stick: "), "{error}");
        for option in ["--memory-stick", "--memory-stick-changes"] {
            let error = refuse(files, "1", &[option]);
            assert!(error.contains(&format!("{option} needs a file")), "{error}");
        }
        let error = refuse(files, "1", &["--memory-stick-changes", "changes"]);
        assert!(error.contains("needs --memory-stick"), "{error}");
    });
}

/// See docs/design.md#saved-states
#[test]
fn a_state_needs_the_same_stick_with_the_same_changes() {
    with_files("stick-state", &SEND_PRESENCE, |files| {
        let (image, changes) = make_image(files);
        let state = near(files, "stick.state");
        let stick = ["--memory-stick", &image, "--memory-stick-changes", &changes];
        let load = ["--load-state", &state];
        make_changes(&image, &changes);
        run(
            files,
            "5",
            &[&stick[..], &["--save-state", &state, "5"]].concat(),
        );
        run(files, "20", &[&stick[..], &load].concat());
        for options in [&[][..], &stick[..2]] {
            let error = refuse(files, "20", &[options, &load].concat());
            assert!(error.contains("Memory Stick"), "{error}");
        }
    });
}
