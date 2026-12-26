use super::{
    saved_states::{near, refuse, run},
    with_files,
};
use console_files::{stick_changes::StickChanges, stick_image::StickImage};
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

/// Sends bits 8 to 10 of 0x1C100080 as one byte after each change: the presence, an insertion and
/// a removal. No program clears the last two, so they stay.
const SEND_EACH_CHANGE: [u32; 16] = [
    0x3C08_BC10, // lui t0, 0xBC10
    0x3C0B_BE4C, // lui t3, 0xBE4C
    0x3409_0301, // ori t1, zero, 0x301
    0xAD69_0030, // sw t1, 0x30(t3)
    0x340C_0008, // ori t4, zero, 8
    0x8D0A_0080, // read: lw t2, 0x80(t0)
    0,
    0x000A_5202, // srl t2, t2, 8
    0x314A_0007, // andi t2, t2, 7
    0x114C_FFFB, // beq t2, t4, read
    0,
    0x000A_6021, // addu t4, zero, t2
    0x254D_0041, // addiu t5, t2, 'A'
    0xAD6D_0000, // sw t5, 0(t3)
    0x1000_FFF6, // b read
    0,
];
/// These frames are not complete, so the tests are short.
const IN_FRAME_2: &str = "3800000";
const IN_FRAME_3: &str = "7500000";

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

#[test]
fn the_user_can_remove_the_stick_and_insert_it_again() {
    with_files("stick-removal", &SEND_EACH_CHANGE, |files| {
        let (image, _) = make_image(files);
        let stick = ["--memory-stick", &image, "--remove-memory-stick"];
        let text = run(files, IN_FRAME_3, &[&stick[..], &["2", "2"]].concat());
        assert!(text.starts_with("DGH\n"), "{text}");
    });
}

#[test]
fn a_run_can_start_without_the_stick() {
    with_files("stick-insertion", &SEND_EACH_CHANGE, |files| {
        let (image, _) = make_image(files);
        let stick = ["--memory-stick", &image, "--remove-memory-stick"];
        let text = run(files, IN_FRAME_2, &[&stick[..], &["1", "1"]].concat());
        assert!(text.starts_with("AD\n"), "{text}");
    });
}

/// The save at the end of frame 1 is before the change. The load must find the same stick.
#[test]
fn a_state_knows_if_the_stick_is_outside() {
    with_files("stick-outside", &SEND_EACH_CHANGE, |files| {
        let (image, _) = make_image(files);
        let state = near(files, "stick.state");
        let stick = ["--memory-stick", &image, "--remove-memory-stick"];
        for (frames, expected) in [(["1", "1"], "AD\n"), (["2", "9"], "DG\n")] {
            let options = [&stick[..], &frames[..]].concat();
            let save = ["--save-state", &state, "3703700"];
            let complete = run(files, IN_FRAME_2, &[&options[..], &save].concat());
            assert!(complete.starts_with(expected), "{complete}");
            let load = ["--load-state", &state];
            let loaded = run(files, IN_FRAME_2, &[&options[..], &load].concat());
            assert_eq!(loaded, complete);
        }
    });
}

#[test]
fn a_removal_needs_a_stick_and_correct_frames() {
    with_files("stick-frames", &SEND_PRESENCE, |files| {
        let (image, _) = make_image(files);
        let error = refuse(files, "1", &["--remove-memory-stick", "1", "2"]);
        assert!(error.contains("needs --memory-stick"), "{error}");
        let stick = ["--memory-stick", &image, "--remove-memory-stick"];
        for (frames, expected) in [
            (&["1"][..], "needs a first frame and a last frame"),
            (&["0", "2"], "FIRST is 0"),
            (&["3", "2"], "LAST is 2"),
        ] {
            let error = refuse(files, "1", &[&stick[..], frames].concat());
            assert!(error.contains(expected), "{error}");
        }
    });
}
